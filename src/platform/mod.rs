//! macOS platform integration: Finder helpers, Trash, sound alerts, and Quick Actions.

pub mod services;

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::archive::{split_name, unique_path};

pub const APP_NAME: &str = "뚝딱 압축";

/// Moves a file or folder to the current user's Trash.
pub fn move_to_trash(path: &Path) -> io::Result<()> {
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    let trash = home.join(".Trash");
    let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let (base, ext) = split_name(&name);
    fs::rename(path, unique_path(&trash, &base, &ext))
}

/// Reveals a path in Finder.
pub fn reveal_in_finder(path: &Path) {
    let _ = Command::new("open").arg("-R").arg(path).spawn();
}

/// Plays the macOS completion sound.
pub fn play_done_sound() {
    let _ = Command::new("afplay").arg("/System/Library/Sounds/Glass.aiff").spawn();
}

fn osascript(lines: &[&str], args: &[&str]) -> Option<String> {
    let mut cmd = Command::new("osascript");
    for l in lines {
        cmd.arg("-e").arg(l);
    }
    cmd.arg("--").args(args);
    let out = cmd.output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim_end_matches('\n').to_string())
}

pub fn notify(message: &str) {
    osascript(
        &["on run argv", "display notification (item 1 of argv) with title (item 2 of argv)", "end run"],
        &[message, APP_NAME],
    );
}

pub fn alert(message: &str) {
    osascript(
        &["on run argv", "display alert (item 2 of argv) message (item 1 of argv)", "end run"],
        &[message, APP_NAME],
    );
}

/// Displays a native macOS password prompt. Returns `None` when cancelled.
pub fn ask_password(prompt: &str) -> Option<String> {
    osascript(
        &[
            "on run argv",
            "text returned of (display dialog (item 1 of argv) default answer \"\" with hidden answer with title (item 2 of argv))",
            "end run",
        ],
        &[prompt, APP_NAME],
    )
}
