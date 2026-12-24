use std::fs;
use std::path::{Path, PathBuf};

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
}
