//! Archive compression writers for ZIP, 7Z, and TAR family formats.

use std::fs::{self, File};
use std::io::{self, BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;

use crate::archive::{counted, names, JobError, Progress, CANCELLED};
use crate::settings::{level_number, Format, Settings};

struct Entry {
    src: PathBuf,
    name: String,
    is_dir: bool,
    size: u64,
}

fn collect(inputs: &[PathBuf], s: &Settings) -> io::Result<Vec<Entry>> {
    let mut out = Vec::new();
    for input in inputs {
        let top = input
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "item".into());
        walk(input, &top, s, &mut out)?;
    }
    Ok(out)
}

fn walk(path: &Path, rel: &str, s: &Settings, out: &mut Vec<Entry>) -> io::Result<()> {
    let last = rel.rsplit('/').next().unwrap_or(rel);
    if s.exclude_mac_junk && names::is_mac_junk(last) {
        return Ok(());
    }
    let link = fs::symlink_metadata(path)?;
    // Avoid infinite symlink directory loops by following file symlinks only.
    let meta = if link.file_type().is_symlink() {
        match fs::metadata(path) {
            Ok(m) if m.is_file() => m,
            _ => return Ok(()),
        }
    } else {
        link
    };
    let name = names::archive_name(rel, s.windows_safe_names);
    if meta.is_dir() {
        out.push(Entry { src: path.to_path_buf(), name, is_dir: true, size: 0 });
        let mut children: Vec<_> = fs::read_dir(path)?.filter_map(|e| e.ok()).collect();
        children.sort_by_key(|e| e.file_name());
        for child in children {
            let child_rel = format!("{rel}/{}", child.file_name().to_string_lossy());
            walk(&child.path(), &child_rel, s, out)?;
        }
    } else if meta.is_file() {
        out.push(Entry { src: path.to_path_buf(), name, is_dir: false, size: meta.len() });
    }
    Ok(())
}

/// Compresses `inputs` into `out` atomically via a temporary `.part` file.
pub fn compress(
    inputs: &[PathBuf],
    out: &Path,
    s: &Settings,
    password: Option<&str>,
    progress: &Progress,
) -> Result<(), JobError> {
    let entries = collect(inputs, s)?;
    if entries.is_empty() {
        return Err(JobError::Other("압축할 파일이 없어요".into()));
    }
    progress.total.store(entries.iter().map(|e| e.size).sum::<u64>().max(1), Ordering::Relaxed);
    let password = password.filter(|p| !p.is_empty() && s.format.supports_password());

    let file_name = out.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let part = out.with_file_name(format!(".{file_name}.part"));
    let result = match s.format {
        Format::Zip => write_zip(&part, &entries, s, password, progress),
        Format::SevenZ => write_7z(&part, &entries, s, password, progress),
        _ => write_tar_family(&part, &entries, s, progress),
    };
    match result {
        Ok(()) => {
            fs::rename(&part, out)?;
            Ok(())
        }
        Err(e) => {
            let _ = fs::remove_file(&part);
            Err(e)
        }
    }
}

fn zip_time(path: &Path) -> zip::DateTime {
    let secs = fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as libc::time_t)
        .unwrap_or(0);
    // ZIP stores local timestamps; convert using the system timezone.
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    unsafe { libc::localtime_r(&secs, &mut tm) };
    zip::DateTime::from_date_and_time(
        (tm.tm_year + 1900).clamp(1980, 2107) as u16,
        (tm.tm_mon + 1) as u8,
        tm.tm_mday as u8,
        tm.tm_hour as u8,
        tm.tm_min as u8,
        tm.tm_sec as u8,
    )
    .unwrap_or_default()
}

fn write_zip(
    part: &Path,
    entries: &[Entry],
    s: &Settings,
    password: Option<&str>,
    progress: &Progress,
) -> Result<(), JobError> {
    use zip::unstable::write::FileOptionsExt;
    use zip::write::SimpleFileOptions;
    use zip::CompressionMethod;

    let zerr = |e: zip::result::ZipError| JobError::Other(format!("ZIP 파일을 만들지 못했어요: {e}"));
    let level = level_number(s.level);
    let mut w = zip::ZipWriter::new(BufWriter::new(File::create(part)?));
    for e in entries {
        progress.set_current(&e.name);
        let mut opts = SimpleFileOptions::default().last_modified_time(zip_time(&e.src));
        if e.is_dir {
            w.add_directory(e.name.as_str(), opts.unix_permissions(0o755)).map_err(zerr)?;
            continue;
        }
        opts = if level == 0 {
            opts.compression_method(CompressionMethod::Stored)
        } else {
            opts.compression_method(CompressionMethod::Deflated).compression_level(Some(level as i64))
        };
        opts = opts.unix_permissions(0o644).large_file(e.size >= u32::MAX as u64);
        if let Some(pw) = password {
            // Default to ZipCrypto for Windows Explorer compatibility unless AES-256 is requested.
            opts = if s.zip_aes {
                opts.with_aes_encryption(zip::AesMode::Aes256, pw)
            } else {
                opts.with_deprecated_encryption(pw.as_bytes()).map_err(zerr)?
            };
        }
        w.start_file(e.name.as_str(), opts).map_err(zerr)?;
        io::copy(&mut counted(BufReader::new(File::open(&e.src)?), progress), &mut w)?;
    }
    w.finish().map_err(zerr)?.flush()?;
    Ok(())
}

fn write_7z(
    part: &Path,
    entries: &[Entry],
    s: &Settings,
    password: Option<&str>,
    progress: &Progress,
) -> Result<(), JobError> {
    use sevenz_rust2::encoder_options::{AesEncoderOptions, Lzma2Options};
    use sevenz_rust2::{ArchiveEntry, ArchiveWriter, EncoderConfiguration, EncoderMethod, Password};

    let serr = |e: sevenz_rust2::Error| match e {
        sevenz_rust2::Error::Io(ref io, _) if io.to_string() == CANCELLED => JobError::Cancelled,
        e => JobError::Other(format!("7Z 파일을 만들지 못했어요: {e}")),
    };
    let level = level_number(s.level);
    let mut w = ArchiveWriter::create(part).map_err(serr)?;
    let mut methods: Vec<EncoderConfiguration> = Vec::new();
    if let Some(pw) = password {
        methods.push(AesEncoderOptions::new(Password::new(pw)).into());
    }
    if level == 0 {
        methods.push(EncoderMethod::COPY.into());
    } else {
        methods.push(Lzma2Options::from_level(level).into());
    }
    w.set_content_methods(methods);
    w.set_encrypt_header(password.is_some() && s.encrypt_file_names);
    for e in entries {
        progress.set_current(&e.name);
        if e.is_dir {
            w.push_archive_entry::<File>(ArchiveEntry::new_directory(&e.name), None).map_err(serr)?;
        } else {
            let reader = counted(BufReader::new(File::open(&e.src)?), progress);
            w.push_archive_entry(ArchiveEntry::from_path(&e.src, e.name.clone()), Some(reader))
                .map_err(serr)?;
        }
    }
    w.finish()?;
    Ok(())
}

fn write_tar_family(part: &Path, entries: &[Entry], s: &Settings, progress: &Progress) -> Result<(), JobError> {
    let level = level_number(s.level);
    let file = BufWriter::new(File::create(part)?);
    match s.format {
        Format::Tar => {
            write_tar(file, entries, progress)?.flush()?;
        }
        Format::TarGz => {
            let enc = flate2::write::GzEncoder::new(file, flate2::Compression::new(level));
            write_tar(enc, entries, progress)?.finish()?.flush()?;
        }
        Format::TarBz2 => {
            let enc = bzip2::write::BzEncoder::new(file, bzip2::Compression::new(level.max(1)));
            write_tar(enc, entries, progress)?.finish()?.flush()?;
        }
        Format::TarXz => {
            let enc = liblzma::write::XzEncoder::new(file, level);
            write_tar(enc, entries, progress)?.finish()?.flush()?;
        }
        Format::Zip | Format::SevenZ => unreachable!("handled by compress"),
    }
    Ok(())
}

fn write_tar<W: Write>(w: W, entries: &[Entry], progress: &Progress) -> io::Result<W> {
    let mut b = tar::Builder::new(w);
    for e in entries {
        progress.set_current(&e.name);
        let meta = fs::metadata(&e.src)?;
        let mut h = tar::Header::new_gnu();
        h.set_metadata(&meta);
        if e.is_dir {
            h.set_entry_type(tar::EntryType::Directory);
            h.set_size(0);
            b.append_data(&mut h, format!("{}/", e.name), io::empty())?;
        } else {
            h.set_size(e.size);
            b.append_data(&mut h, &e.name, counted(BufReader::new(File::open(&e.src)?), progress))?;
        }
    }
    b.into_inner()
}
