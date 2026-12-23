//! Reading and writing files, for the rest of the crate and the `parity` program. An
//! error is text that names the file, ready to show.

use std::fs;
use std::path::{Path, PathBuf};

/// Every JSON file in a folder and the folders inside it, in order. A missing folder
/// has none.
///
/// # Errors
///
/// If a folder can't be read.
pub fn json_files(top: &Path) -> Result<Vec<PathBuf>, String> {
    let mut found = Vec::new();
    let mut folders = vec![top.to_path_buf()];
    while let Some(folder) = folders.pop() {
        if !folder.exists() {
            continue;
        }
        for path in list(&folder)? {
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|e| e == "json") {
                found.push(path);
            }
        }
    }
    found.sort();
    Ok(found)
}

/// What's in a folder, in no particular order.
pub(crate) fn list(folder: &Path) -> Result<Vec<PathBuf>, String> {
    fs::read_dir(folder)
        .and_then(|entries| entries.map(|entry| Ok(entry?.path())).collect())
        .map_err(|e| format!("{}: {e}", folder.display()))
}

/// Reads a file as text.
pub(crate) fn read(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

/// Reads a JSON file.
///
/// # Errors
///
/// If it can't be read, or isn't what's expected.
pub fn read_json<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T, String> {
    parse_json(path, &read(path)?)
}

/// Reads JSON that came from the file at `path`, which is only named in an error.
pub(crate) fn parse_json<T: serde::de::DeserializeOwned>(
    path: &Path,
    text: &str,
) -> Result<T, String> {
    serde_json::from_str(text).map_err(|e| format!("{}: {e}", path.display()))
}

/// Writes a file, and the folders it's in if they're missing.
///
/// # Errors
///
/// If it can't be written.
pub fn write_file(path: &Path, text: &str) -> Result<(), String> {
    path.parent()
        .map_or(Ok(()), fs::create_dir_all)
        .and_then(|()| fs::write(path, text))
        .map_err(|e| format!("{}: {e}", path.display()))
}

/// Reads a JSON file, or gives an empty value if there isn't one.
///
/// # Errors
///
/// If it's there but can't be read.
pub fn read_or_empty<T: Default + serde::de::DeserializeOwned>(path: &Path) -> Result<T, String> {
    if path.exists() {
        read_json(path)
    } else {
        Ok(T::default())
    }
}
