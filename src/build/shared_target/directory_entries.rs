use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

pub struct DirectoryEntries;

impl DirectoryEntries {
    pub fn of(directory: &Path) -> Vec<PathBuf> {
        fs::read_dir(directory)
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.path())
            .collect()
    }

    pub fn name_of(path: &Path) -> String {
        path.file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    }

    pub fn modified(path: &Path) -> Option<SystemTime> {
        fs::metadata(path).ok()?.modified().ok()
    }
}
