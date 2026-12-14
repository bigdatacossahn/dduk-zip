//! Archive detection and extraction for ZIP, 7Z, RAR, TAR, GZ, BZ2, and XZ.

use std::fs::{self, File};
use std::io::{self, BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;

use crate::archive::{counted, names, split_name, unique_path, JobError, Progress, CANCELLED};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Zip,
    SevenZ,
    Rar,
    Tar,
    TarGz,
    TarBz2,
    TarXz,
    Gz,
    Bz2,
    Xz,
}

const ARCHIVE_EXTENSIONS: [&str; 16] = [
    ".tar.gz", ".tar.bz2", ".tar.xz", ".tgz", ".tbz", ".tbz2", ".txz", ".zip", ".7z", ".rar", ".tar",
    ".gz", ".bz2", ".xz", ".zipx", ".cbz",
];

/// Returns the filename stem without its archive extension (e.g. `"a.tar.gz"` -> `"a"`).
pub fn archive_stem(path: &Path) -> String {
    let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let lower = name.to_lowercase();
    for ext in ARCHIVE_EXTENSIONS {
        if lower.ends_with(ext) && lower.len() > ext.len() {
            return name[..name.len() - ext.len()].to_string();
        }
    }
    split_name(&name).0
}

/// Extension-based check for automatic compress/extract routing.
pub fn looks_like_archive(path: &Path) -> bool {
    let lower = path.to_string_lossy().to_lowercase();
    path.is_file() && ARCHIVE_EXTENSIONS.iter().any(|e| lower.ends_with(e))
}

fn has_tar_header<R: Read>(mut r: R) -> bool {
    let mut buf = [0u8; 512];
    let mut got = 0;
    while got < buf.len() {
        match r.read(&mut buf[got..]) {
            Ok(0) | Err(_) => break,
            Ok(n) => got += n,
        }
    }
    got >= 262 && &buf[257..262] == b"ustar"
}

/// Detects archive format by inspecting magic bytes.
pub fn detect(path: &Path) -> Option<Kind> {
    let mut head = [0u8; 512];
    let n = File::open(path).ok()?.read(&mut head).ok()?;
    let h = &head[..n];
    let open = || BufReader::new(File::open(path).expect("file was just opened"));
    if h.starts_with(b"PK\x03\x04") || h.starts_with(b"PK\x05\x06") {
        Some(Kind::Zip)
    } else if h.starts_with(&[0x37, 0x7A, 0xBC, 0xAF, 0x27, 0x1C]) {
        Some(Kind::SevenZ)
    } else if h.starts_with(b"Rar!\x1a\x07") {
        Some(Kind::Rar)
    } else if h.starts_with(&[0x1f, 0x8b]) {
        Some(if has_tar_header(flate2::read::MultiGzDecoder::new(open())) { Kind::TarGz } else { Kind::Gz })
    } else if h.starts_with(b"BZh") {
        Some(if has_tar_header(bzip2::read::MultiBzDecoder::new(open())) { Kind::TarBz2 } else { Kind::Bz2 })
    } else if h.starts_with(&[0xFD, b'7', b'z', b'X', b'Z', 0x00]) {
        Some(if has_tar_header(liblzma::read::XzDecoder::new_multi_decoder(open())) {
            Kind::TarXz
        } else {
            Kind::Xz
        })
    } else if h.len() >= 262 && &h[257..262] == b"ustar" {
        Some(Kind::Tar)
    } else {
        None
    }
}

/// Extracts `archive` into `dest_dir`.
/// A single top-level entry is moved out directly; multiple entries stay inside a new folder.
pub fn extract(
    archive: &Path,
    dest_dir: &Path,
    password: Option<&str>,
    progress: &Progress,
) -> Result<PathBuf, JobError> {
    let kind = detect(archive).ok_or_else(|| JobError::Other("지원하지 않는 압축 형식이에요".into()))?;
    let password = password.filter(|p| !p.is_empty());
    let stem = archive_stem(archive);
    let tmp = dest_dir.join(format!(".{stem}.풀는중-{}", std::process::id()));
    fs::create_dir_all(&tmp)?;
    let result = match kind {
        Kind::Zip => extract_zip(archive, &tmp, password, progress),
        Kind::SevenZ => extract_7z(archive, &tmp, password, progress),
        Kind::Rar => extract_rar(archive, &tmp, password, progress),
        _ => extract_stream(archive, kind, &tmp, &stem, progress),
    };
    if let Err(e) = result {
        let _ = fs::remove_dir_all(&tmp);
        return Err(e);
    }
    let items: Vec<_> = fs::read_dir(&tmp)?.filter_map(|e| e.ok()).collect();
    if items.len() == 1 {
        let item = items[0].path();
        let (base, ext) = if item.is_dir() {
            (items[0].file_name().to_string_lossy().to_string(), String::new())
        } else {
            split_name(&items[0].file_name().to_string_lossy())
        };
        let target = unique_path(dest_dir, &base, &ext);
        fs::rename(&item, &target)?;
        let _ = fs::remove_dir(&tmp);
        Ok(target)
    } else {
        let target = unique_path(dest_dir, &stem, "");
        fs::rename(&tmp, &target)?;
        Ok(target)
    }
}

/// Resolves an archive entry destination, skipping macOS junk and unsafe traversal paths.
fn target_for(root: &Path, name: &str) -> Option<PathBuf> {
    if names::path_has_mac_junk(name) {
        return None;
    }
    names::safe_relative(name).map(|rel| root.join(rel))
}

fn write_file<R: Read + ?Sized>(reader: &mut R, target: &Path, progress: &Progress) -> Result<(), JobError> {
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut out = BufWriter::new(File::create(target)?);
    io::copy(&mut counted(reader, progress), &mut out)?;
    out.flush()?;
    Ok(())
}

fn extract_zip(archive: &Path, root: &Path, password: Option<&str>, progress: &Progress) -> Result<(), JobError> {
    use zip::result::ZipError;
    let zerr = |e: ZipError| match e {
        ZipError::InvalidPassword => JobError::WrongPassword,
        ZipError::UnsupportedArchive(m) if m == ZipError::PASSWORD_REQUIRED => JobError::NeedPassword,
        ZipError::Io(io) => JobError::from(io),
        e => JobError::Other(format!("ZIP 파일을 읽지 못했어요: {e}")),
    };
    let mut za = zip::ZipArchive::new(BufReader::new(File::open(archive)?)).map_err(zerr)?;
    let mut total = 0;
    for i in 0..za.len() {
        total += za.by_index_raw(i).map_err(zerr)?.size();
    }
    progress.total.store(total.max(1), Ordering::Relaxed);

    for i in 0..za.len() {
        let (name, encrypted, is_dir, mode, size) = {
            let z = za.by_index_raw(i).map_err(zerr)?;
            (names::decode_zip_name(z.name_raw()), z.encrypted(), z.is_dir(), z.unix_mode(), z.size())
        };
        let Some(target) = target_for(root, &name) else {
            progress.done.fetch_add(size, Ordering::Relaxed);
            continue;
        };
        progress.set_current(&name);
        if is_dir {
            fs::create_dir_all(&target)?;
            continue;
        }
        let mut z = if encrypted {
            let pw = password.ok_or(JobError::NeedPassword)?;
            za.by_index_decrypt(i, pw.as_bytes()).map_err(zerr)?
        } else {
            za.by_index(i).map_err(zerr)?
        };
        match write_file(&mut z, &target, progress) {
            // Wrong classic ZipCrypto passwords often surface as CRC errors at stream end.
            Err(JobError::Other(_)) if encrypted => return Err(JobError::WrongPassword),
            r => r?,
        }
        drop(z);
        if let Some(m) = mode {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&target, fs::Permissions::from_mode((m & 0o777) | 0o600));
        }
    }
    Ok(())
}

fn extract_7z(archive: &Path, root: &Path, password: Option<&str>, progress: &Progress) -> Result<(), JobError> {
    use sevenz_rust2::{ArchiveReader, Error, Password};
    let serr = |e: Error| match e {
        Error::PasswordRequired => JobError::NeedPassword,
        Error::MaybeBadPassword(_) => JobError::WrongPassword,
        Error::Io(ref io, _) if io.to_string() == CANCELLED => JobError::Cancelled,
        e => JobError::Other(format!("7Z 파일을 읽지 못했어요: {e}")),
    };
    let pw = password.map(Password::new).unwrap_or_else(Password::empty);
    let mut r = ArchiveReader::open(archive, pw).map_err(serr)?;
    let total: u64 = r.archive().files.iter().map(|f| f.size).sum();
    progress.total.store(total.max(1), Ordering::Relaxed);
    let mut failure: Option<JobError> = None;
    let res = r.for_each_entries(|entry, reader| {
        let name = entry.name().to_string();
        let Some(target) = target_for(root, &name) else {
            io::copy(reader, &mut io::sink())?;
            progress.done.fetch_add(entry.size(), Ordering::Relaxed);
            return Ok(true);
        };
        progress.set_current(&name);
        if entry.is_directory() {
            fs::create_dir_all(&target)?;
            return Ok(true);
        }
        if let Err(e) = write_file(reader, &target, progress) {
            failure = Some(e);
            return Ok(false);
        }
        Ok(true)
    });
    if let Some(e) = failure {
        return Err(e);
    }
    res.map_err(serr)
}

fn extract_rar(archive: &Path, root: &Path, password: Option<&str>, progress: &Progress) -> Result<(), JobError> {
    use unrar::error::Code;
    let rerr = |e: unrar::error::UnrarError| match e.code {
        Code::MissingPassword => JobError::NeedPassword,
        Code::BadPassword => JobError::WrongPassword,
        _ => JobError::Other(format!("RAR 파일을 읽지 못했어요: {e}")),
    };
    let path = archive.to_path_buf();
    let total: u64 = unrar::Archive::new(&path)
        .open_for_listing()
        .map(|list| list.filter_map(|h| h.ok()).map(|h| h.unpacked_size).sum())
        .unwrap_or(0);
    progress.total.store(total.max(1), Ordering::Relaxed);
    let opened = match password {
        Some(pw) => unrar::Archive::with_password(&path, pw),
        None => unrar::Archive::new(&path),
    };
    let mut arc = opened.open_for_processing().map_err(rerr)?;
    while let Some(header) = arc.read_header().map_err(rerr)? {
        if progress.cancel.load(Ordering::Relaxed) {
            return Err(JobError::Cancelled);
        }
        let name = header.entry().filename.to_string_lossy().to_string();
        let size = header.entry().unpacked_size;
        let is_dir = header.entry().is_directory();
        match target_for(root, &name) {
            Some(target) if !is_dir => {
                progress.set_current(&name);
                if let Some(parent) = target.parent() {
                    fs::create_dir_all(parent)?;
                }
                arc = header.extract_to(&target).map_err(rerr)?;
            }
            Some(target) => {
                fs::create_dir_all(&target)?;
                arc = header.skip().map_err(rerr)?;
            }
            None => arc = header.skip().map_err(rerr)?,
        }
        progress.done.fetch_add(size, Ordering::Relaxed);
    }
    Ok(())
}

fn extract_stream(archive: &Path, kind: Kind, root: &Path, stem: &str, progress: &Progress) -> Result<(), JobError> {
    progress.total.store(fs::metadata(archive)?.len().max(1), Ordering::Relaxed);
    let input = counted(BufReader::new(File::open(archive)?), progress);
    let reader: Box<dyn Read + '_> = match kind {
        Kind::Tar => Box::new(input),
        Kind::TarGz | Kind::Gz => Box::new(flate2::read::MultiGzDecoder::new(input)),
        Kind::TarBz2 | Kind::Bz2 => Box::new(bzip2::read::MultiBzDecoder::new(input)),
        Kind::TarXz | Kind::Xz => Box::new(liblzma::read::XzDecoder::new_multi_decoder(input)),
        Kind::Zip | Kind::SevenZ | Kind::Rar => unreachable!("handled by extract"),
    };
    if matches!(kind, Kind::Gz | Kind::Bz2 | Kind::Xz) {
        let mut reader = reader;
        let mut out = BufWriter::new(File::create(root.join(stem))?);
        io::copy(&mut reader, &mut out)?;
        out.flush()?;
        return Ok(());
    }
    let mut a = tar::Archive::new(reader);
    for entry in a.entries()? {
        let mut entry = entry?;
        let name = entry.path()?.to_string_lossy().to_string();
        let Some(target) = target_for(root, &name) else { continue };
        progress.set_current(&name);
        match entry.header().entry_type() {
            tar::EntryType::Directory => fs::create_dir_all(&target)?,
            tar::EntryType::Regular | tar::EntryType::Continuous | tar::EntryType::GNUSparse => {
                if let Some(parent) = target.parent() {
                    fs::create_dir_all(parent)?;
                }
                entry.unpack(&target)?;
            }
            // Skip symlinks and device entries to prevent path escapes.
            _ => {}
        }
    }
    Ok(())
}
