//! Core archive engine: compression, extraction, progress tracking, and filename safety.

pub mod compress;
pub mod extract;
pub mod names;

use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;

pub use compress::compress;
pub use extract::{extract, looks_like_archive};

/// Shared progress and cancellation state between a worker thread and the UI.
#[derive(Default)]
pub struct Progress {
    pub done: AtomicU64,
    pub total: AtomicU64,
    pub current: Mutex<String>,
    pub cancel: AtomicBool,
}

impl Progress {
    pub fn fraction(&self) -> f32 {
        let total = self.total.load(Ordering::Relaxed);
        if total == 0 {
            return 0.0;
        }
        (self.done.load(Ordering::Relaxed) as f64 / total as f64).min(1.0) as f32
    }

    pub(crate) fn set_current(&self, name: &str) {
        if let Ok(mut c) = self.current.lock() {
            *c = name.to_string();
        }
    }
}

#[derive(Debug)]
pub enum JobError {
    NeedPassword,
    WrongPassword,
    Cancelled,
    Other(String),
}

impl std::fmt::Display for JobError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            JobError::NeedPassword => write!(f, "비밀번호가 걸린 압축 파일이에요"),
            JobError::WrongPassword => write!(f, "비밀번호가 맞지 않아요"),
            JobError::Cancelled => write!(f, "취소했어요"),
            JobError::Other(m) => write!(f, "{m}"),
        }
    }
}

impl From<io::Error> for JobError {
    fn from(e: io::Error) -> Self {
        if e.to_string() == CANCELLED {
            JobError::Cancelled
        } else {
            JobError::Other(format!("파일을 읽거나 쓰지 못했어요: {e}"))
        }
    }
}

pub(crate) const CANCELLED: &str = "job cancelled";

/// Byte-counting reader wrapper that updates progress and honors cancellation.
pub(crate) struct Counted<'a, R> {
    inner: R,
    progress: &'a Progress,
}

impl<R: Read> Read for Counted<'_, R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.progress.cancel.load(Ordering::Relaxed) {
            return Err(io::Error::other(CANCELLED));
        }
        let n = self.inner.read(buf)?;
        self.progress.done.fetch_add(n as u64, Ordering::Relaxed);
        Ok(n)
    }
}

pub(crate) fn counted<R: Read>(inner: R, progress: &Progress) -> Counted<'_, R> {
    Counted { inner, progress }
}

/// Derives the base output name for a new archive.
pub fn archive_base_name(inputs: &[PathBuf]) -> String {
    if inputs.len() == 1 {
        let p = &inputs[0];
        let name = if p.is_dir() {
            p.file_name()
        } else {
            p.file_stem()
        };
        if let Some(n) = name {
            return n.to_string_lossy().to_string();
        }
    }
    "압축파일".to_string()
}

/// Generates a non-colliding path: `"name.ext"`, `"name 2.ext"`, `"name 3.ext"`, ...
pub fn unique_path(dir: &Path, base: &str, ext: &str) -> PathBuf {
    let make = |n: u32| {
        let stem = if n == 1 {
            base.to_string()
        } else {
            format!("{base} {n}")
        };
        if ext.is_empty() {
            dir.join(stem)
        } else {
            dir.join(format!("{stem}.{ext}"))
        }
    };
    let mut n = 1;
    loop {
        let p = make(n);
        if !p.exists() && fs::symlink_metadata(&p).is_err() {
            return p;
        }
        n += 1;
    }
}

pub(crate) fn split_name(file_name: &str) -> (String, String) {
    match file_name.rfind('.') {
        Some(i) if i > 0 => (file_name[..i].to_string(), file_name[i + 1..].to_string()),
        _ => (file_name.to_string(), String::new()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::archive::extract::{archive_stem, detect, Kind};
    use crate::settings::{Format, Settings};
    use unicode_normalization::UnicodeNormalization;

    fn temp_dir(tag: &str) -> PathBuf {
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let n = N.fetch_add(1, Ordering::SeqCst);
        let d = std::env::temp_dir().join(format!("ddukzip-test-{tag}-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn sample(root: &Path) -> PathBuf {
        let nfd_name: String = "한글 폴더".nfd().collect();
        let folder = root.join(nfd_name);
        fs::create_dir_all(folder.join("안쪽")).unwrap();
        fs::write(folder.join("보고서.txt"), "안녕하세요 ".repeat(500)).unwrap();
        fs::write(folder.join("안쪽/data.bin"), vec![7u8; 10_000]).unwrap();
        fs::write(folder.join(".DS_Store"), b"junk").unwrap();
        fs::write(folder.join("._보고서.txt"), b"junk").unwrap();
        folder
    }

    fn round_trip(format: Format, password: Option<&str>) {
        let root = temp_dir(format.extension());
        let folder = sample(&root);
        let s = Settings { format, ..Settings::default() };
        let out = root.join(format!("결과.{}", format.extension()));
        compress(&[folder], &out, &s, password, &Progress::default()).unwrap();
        let dest = root.join("풀기");
        fs::create_dir_all(&dest).unwrap();
        if let (Some(_), Kind::Zip | Kind::SevenZ) = (password, detect(&out).unwrap()) {
            assert!(matches!(extract(&out, &dest, None, &Progress::default()), Err(JobError::NeedPassword)));
        }
        let made = extract(&out, &dest, password, &Progress::default()).unwrap();
        assert_eq!(made.file_name().unwrap().to_str().unwrap(), "한글 폴더", "NFC name for {format:?}");
        assert!(made.join("보고서.txt").is_file());
        assert_eq!(fs::read(made.join("안쪽/data.bin")).unwrap().len(), 10_000);
        assert!(!made.join(".DS_Store").exists());
        assert!(!made.join("._보고서.txt").exists());
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn zip_round_trip() {
        round_trip(Format::Zip, None);
    }
    #[test]
    fn zip_password_round_trip() {
        round_trip(Format::Zip, Some("비밀1234"));
    }
    #[test]
    fn seven_z_round_trip() {
        round_trip(Format::SevenZ, None);
    }
    #[test]
    fn seven_z_password_round_trip() {
        round_trip(Format::SevenZ, Some("pw"));
    }
    #[test]
    fn tar_family_round_trip() {
        round_trip(Format::Tar, None);
        round_trip(Format::TarGz, None);
        round_trip(Format::TarBz2, None);
        round_trip(Format::TarXz, None);
    }

    #[test]
    fn stem_and_unique_names() {
        assert_eq!(archive_stem(Path::new("/a/b.tar.gz")), "b");
        assert_eq!(archive_stem(Path::new("/a/사진.zip")), "사진");
        let root = temp_dir("unique");
        fs::write(root.join("a.zip"), b"").unwrap();
        assert_eq!(unique_path(&root, "a", "zip"), root.join("a 2.zip"));
        fs::remove_dir_all(&root).unwrap();
    }
}
