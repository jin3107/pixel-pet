//! The files under %APPDATA%\pixel-pet-native.

use std::path::{Path, PathBuf};

pub fn path(name: &str) -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("APPDATA")?).join("pixel-pet-native").join(name))
}

pub fn prepare(path: &Path) {
    if let Some(folder) = path.parent() {
        let _ = std::fs::create_dir_all(folder);
    }
}

pub fn read(name: &str) -> Option<String> {
    std::fs::read_to_string(path(name)?).ok()
}

/// A choice that cannot be saved still applies until the program ends.
pub fn write(name: &str, text: &str) -> Option<PathBuf> {
    let path = path(name)?;
    prepare(&path);
    std::fs::write(&path, text).ok()?;
    Some(path)
}

pub fn open(name: &str) {
    if let Some(path) = path(name) {
        let _ = std::process::Command::new("notepad.exe").arg(path).spawn();
    }
}
