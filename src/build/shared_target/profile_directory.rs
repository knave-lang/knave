use std::path::{Path, PathBuf};

use super::compiler_temporary::CompilerTemporary;
use super::crate_fingerprint::CrateFingerprint;
use super::directory_entries::DirectoryEntries;
use super::shared_path::SharedPath;
use crate::build::file_lock::FileLock;

pub struct ProfileDirectory {
    path: PathBuf,
}

impl ProfileDirectory {
    pub const CRATES: &str = "deps";
    pub const FINGERPRINTS_THEN_OUTPUT: [&str; 3] =
        [CrateFingerprint::DIRECTORY, Self::CRATES, "build"];
    const CARGO_LOCKS: [&str; 3] = [".cargo-lock", ".cargo-build-lock", ".cargo-artifact-lock"];

    pub fn under(target: &Path) -> Vec<Self> {
        let children = DirectoryEntries::of(target);
        let platform_profiles = children
            .iter()
            .flat_map(|child| DirectoryEntries::of(child));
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

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn name(&self) -> String {
        SharedPath::name_of(&self.path)
    }

    pub fn output_paths(&self) -> Vec<PathBuf> {
        Self::FINGERPRINTS_THEN_OUTPUT
            .iter()
            .flat_map(|directory| DirectoryEntries::of(&self.path.join(directory)))
            .collect()
    }

    pub fn compiler_temporaries(&self) -> Vec<PathBuf> {
        let mut directories = DirectoryEntries::of(&self.path.join(Self::CRATES));
        directories.retain(|path| {
            path.is_dir() && CompilerTemporary::has_name(&SharedPath::name_of(path))
        });
        directories
    }

    pub fn copied_files(&self) -> Vec<PathBuf> {
        let mut files = DirectoryEntries::of(&self.path);
        files.retain(|path| path.is_file());
        files
    }
}
