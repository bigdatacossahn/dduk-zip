//! Filename normalization, Windows compatibility sanitization, and macOS junk filtering.

use unicode_normalization::UnicodeNormalization;

/// macOS-only metadata and resource fork entries excluded from archives.
pub fn is_mac_junk(name: &str) -> bool {
    const EXACT: [&str; 10] = [
        ".DS_Store",
        ".localized",
        ".Spotlight-V100",
        ".Trash",
        ".Trashes",
        ".background",
        ".TemporaryItems",
        ".fseventsd",
        ".VolumeIcon.icns",
        "__MACOSX",
    ];
    EXACT.contains(&name)
        || name.starts_with("._")
        || name.starts_with(".FBC")
        || name.starts_with(".com.apple.timemachine.")
}

/// Returns true when any path segment is macOS-only metadata.
pub fn path_has_mac_junk(path: &str) -> bool {
    path.split(['/', '\\']).any(is_mac_junk)
}

/// Normalizes a single path segment for Windows:
/// - Converts macOS NFD Unicode to NFC (prevents decomposed Korean letters on Windows)
/// - Replaces Windows-forbidden characters (`\ : * ? " < > |` and control chars `< 0x20`) with `_`
/// - Strips trailing dots and spaces
/// - Prefixes Windows reserved device names (`CON`, `PRN`, `AUX`, `NUL`, `COM1`..`COM9`, `LPT1`..`LPT9`) with `_`
pub fn windows_safe_part(part: &str) -> String {
    let nfc: String = part.nfc().collect();
    let mut out: String = nfc
        .chars()
        .map(|c| match c {
            '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            c if (c as u32) < 0x20 => '_',
            c => c,
        })
        .collect();
    while out.ends_with('.') || out.ends_with(' ') {
        out.pop();
    }
    if out.is_empty() {
        out.push('_');
    }
    let stem = out.split('.').next().unwrap_or("").to_ascii_uppercase();
    const RESERVED: [&str; 22] = [
        "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7",
        "COM8", "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
    ];
    if RESERVED.contains(&stem.as_str()) {
        out.insert(0, '_');
    }
    out
}

/// Applies Unicode NFC normalization and optional Windows-safe sanitization to a `/`-separated path.
pub fn archive_name(rel: &str, windows_safe: bool) -> String {
    if !windows_safe {
        return rel.nfc().collect();
    }
    rel.split('/')
        .filter(|p| !p.is_empty())
        .map(windows_safe_part)
        .collect::<Vec<_>>()
        .join("/")
}

/// Sanitizes an archive entry path against directory traversal (`..`, absolute roots, drive letters).
pub fn safe_relative(name: &str) -> Option<std::path::PathBuf> {
    let mut out = std::path::PathBuf::new();
    for part in name.split(['/', '\\']) {
        match part {
            "" | "." | ".." => continue,
            p if p.ends_with(':') => continue,
            p => out.push(p.nfc().collect::<String>()),
        }
    }
    if out.as_os_str().is_empty() {
        None
    } else {
        Some(out)
    }
}

/// Decodes a raw ZIP filename: UTF-8 first, falling back to Korean CP949/EUC-KR for legacy Windows ZIPs.
pub fn decode_zip_name(raw: &[u8]) -> String {
    match std::str::from_utf8(raw) {
        Ok(s) => s.to_string(),
        Err(_) => encoding_rs::EUC_KR.decode(raw).0.into_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nfd_korean_becomes_nfc() {
        let nfd: String = "한글 문서.txt".nfd().collect();
        assert_ne!(nfd, "한글 문서.txt");
        assert_eq!(archive_name(&nfd, true), "한글 문서.txt");
    }

    #[test]
    fn windows_bad_characters_are_replaced() {
        assert_eq!(windows_safe_part("a:b?.txt "), "a_b_.txt");
        assert_eq!(windows_safe_part("CON.txt"), "_CON.txt");
    }

    #[test]
    fn junk_is_found() {
        assert!(path_has_mac_junk("folder/.DS_Store"));
        assert!(path_has_mac_junk("__MACOSX/a/._b"));
        assert!(!path_has_mac_junk("folder/file.txt"));
    }

    #[test]
    fn unsafe_paths_are_cleaned() {
        assert_eq!(safe_relative("../../etc/x").unwrap(), std::path::PathBuf::from("etc/x"));
        assert!(safe_relative("/").is_none());
    }

    #[test]
    fn cp949_name_is_decoded() {
        let (bytes, _, _) = encoding_rs::EUC_KR.encode("보고서.hwp");
        assert_eq!(decode_zip_name(&bytes), "보고서.hwp");
    }
}
