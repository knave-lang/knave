use std::fs;
use std::path::{Path, PathBuf};

use super::output_name::OutputName;
use crate::build::file_lock::FileLock;

pub struct ProfileDirectory {
    path: PathBuf,
}

impl ProfileDirectory {
    const FINGERPRINTS: &str = ".fingerprint";
    const CRATES: &str = "deps";
    const FINGERPRINTS_THEN_OUTPUT: [&str; 3] = [Self::FINGERPRINTS, Self::CRATES, "build"];
    const INCREMENTAL_DATA: &str = "incremental";
    const CARGO_LOCKS: [&str; 3] = [".cargo-lock", ".cargo-build-lock", ".cargo-artifact-lock"];

    pub fn under(target: &Path) -> Vec<Self> {
        let children = Self::entries(target);
        let platform_profiles = children.iter().flat_map(|child| Self::entries(child));
        platform_profiles
            .chain(children.iter().cloned())
            .map(|path| Self { path })
            .filter(Self::is_used_by_cargo)
            .collect()
    }

    fn is_used_by_cargo(&self) -> bool {
        Self::CARGO_LOCKS
            .iter()
            .any(|lock| self.path.join(lock).is_file())
    }

    pub fn lock_all(profiles: &[Self]) -> Option<Vec<FileLock>> {
        profiles
            .iter()
            .flat_map(|profile| Self::CARGO_LOCKS.map(|lock| profile.path.join(lock)))
            .map(|lock| FileLock::try_acquire(&lock).ok().flatten())
            .collect()
    }

    pub fn name(&self) -> String {
        Self::file_name(&self.path)
    }

    pub fn units(&self) -> Vec<PathBuf> {
        Self::FINGERPRINTS_THEN_OUTPUT
            .iter()
            .flat_map(|directory| Self::entries(&self.path.join(directory)))
            .collect()
    }

    pub fn fingerprints(&self) -> Vec<PathBuf> {
        Self::entries(&self.path.join(Self::FINGERPRINTS))
    }

    pub fn compiler_temporaries(&self) -> Vec<PathBuf> {
        let mut directories = Self::entries(&self.path.join(Self::CRATES));
        directories.retain(|path| {
            path.is_dir() && OutputName::is_compiler_temporary(&Self::file_name(path))
        });
        directories
    }

    pub fn copied_files(&self) -> Vec<PathBuf> {
        let mut files = Self::entries(&self.path);
        files.retain(|path| path.is_file());
        files
    }

    pub fn incremental_data(&self) -> Vec<PathBuf> {
        Self::entries(&self.path.join(Self::INCREMENTAL_DATA))
    }

    pub fn file_name(path: &Path) -> String {
        path.file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    }

    pub fn entries(directory: &Path) -> Vec<PathBuf> {
        fs::read_dir(directory)
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.path())
            .collect()
    }
}
