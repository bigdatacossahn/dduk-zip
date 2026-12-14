//! User preferences persisted as JSON in `~/Library/Application Support/DdukZip/settings.json`.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
pub enum Format {
    Zip,
    SevenZ,
    Tar,
    TarGz,
    TarBz2,
    TarXz,
}

impl Format {
    pub const ALL: [Format; 6] = [
        Format::Zip,
        Format::SevenZ,
        Format::Tar,
        Format::TarGz,
        Format::TarBz2,
        Format::TarXz,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Format::Zip => "ZIP",
            Format::SevenZ => "7Z",
            Format::Tar => "TAR",
            Format::TarGz => "TAR.GZ",
            Format::TarBz2 => "TAR.BZ2",
            Format::TarXz => "TAR.XZ",
        }
    }

    pub fn extension(self) -> &'static str {
        match self {
            Format::Zip => "zip",
            Format::SevenZ => "7z",
            Format::Tar => "tar",
            Format::TarGz => "tar.gz",
            Format::TarBz2 => "tar.bz2",
            Format::TarXz => "tar.xz",
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            Format::Zip => "윈도우·맥 어디서나 바로 열려요",
            Format::SevenZ => "더 작게 압축돼요 (윈도우는 7-Zip 필요)",
            Format::Tar => "압축 없이 하나로 묶기만 해요",
            Format::TarGz => "리눅스·서버에서 많이 써요",
            Format::TarBz2 => "gzip보다 조금 더 작아요",
            Format::TarXz => "tar 중에서 가장 작아요",
        }
    }

    pub fn supports_password(self) -> bool {
        matches!(self, Format::Zip | Format::SevenZ)
    }
}

/// Six compression level presets mapped to standard 0..9 encoder levels.
pub const LEVELS: [(&str, u32); 6] = [
    ("저장만", 0),
    ("가장 빠르게", 1),
    ("빠르게", 3),
    ("보통", 5),
    ("작게", 7),
    ("가장 작게", 9),
];

/// Returns the numeric compression level for `index`, falling back to normal (5).
pub fn level_number(index: usize) -> u32 {
    LEVELS.get(index).map(|l| l.1).unwrap_or(5)
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, Debug)]
pub enum SaveLocation {
    NextToOriginal,
    AskEachTime,
    Folder(PathBuf),
}

#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(default)]
pub struct Settings {
    pub format: Format,
    pub level: usize,
    pub windows_safe_names: bool,
    pub exclude_mac_junk: bool,
    pub zip_aes: bool,
    pub encrypt_file_names: bool,
    pub separate_items: bool,
    pub save_location: SaveLocation,
    pub show_after_compress: bool,
    pub show_after_extract: bool,
    pub trash_after_compress: bool,
    pub trash_after_extract: bool,
    pub play_sound: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            format: Format::Zip,
            level: 3,
            windows_safe_names: true,
            exclude_mac_junk: true,
            zip_aes: false,
            encrypt_file_names: false,
            separate_items: false,
            save_location: SaveLocation::NextToOriginal,
            show_after_compress: false,
            show_after_extract: false,
            trash_after_compress: false,
            trash_after_extract: false,
            play_sound: true,
        }
    }
}

pub fn config_dir() -> PathBuf {
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    home.join("Library/Application Support/DdukZip")
}

impl Settings {
    pub fn load() -> Settings {
        std::fs::read_to_string(config_dir().join("settings.json"))
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        let dir = config_dir();
        if std::fs::create_dir_all(&dir).is_ok() {
            if let Ok(text) = serde_json::to_string_pretty(self) {
                let _ = std::fs::write(dir.join("settings.json"), text);
            }
        }
    }
}
