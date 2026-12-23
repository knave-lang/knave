use std::path::{Path, PathBuf};

use super::compiler_temporary::CompilerTemporary;
use super::crate_invocations::CrateInvocations;
use super::directory_entries::DirectoryEntries;
use super::incremental_data::IncrementalData;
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

    pub fn name(&self) -> String {
        DirectoryEntries::name_of(&self.path)
    }

    pub fn units(&self) -> Vec<PathBuf> {
        Self::FINGERPRINTS_THEN_OUTPUT
            .iter()
            .flat_map(|directory| DirectoryEntries::of(&self.path.join(directory)))
            .collect()
    }

    pub fn compiler_temporaries(&self) -> Vec<PathBuf> {
        let mut directories = DirectoryEntries::of(&self.path.join(Self::CRATES));
        directories.retain(|path| {
            path.is_dir() && CompilerTemporary::has_name(&DirectoryEntries::name_of(path))
        });
        directories
    }

    pub fn copied_files(&self) -> Vec<PathBuf> {
        let mut files = DirectoryEntries::of(&self.path);
        files.retain(|path| path.is_file());
        files
    }

    pub fn incremental_data(&self) -> Vec<IncrementalData> {
        let fingerprints = DirectoryEntries::of(&self.path.join(Self::FINGERPRINTS));
        let invocations = CrateInvocations::of(&fingerprints);
        DirectoryEntries::of(&self.path.join(Self::INCREMENTAL_DATA))
            .into_iter()
            .map(|path| IncrementalData {
                unit: invocations.writer_of(&path).map(str::to_string),
                path,
            })
            .collect()
    }
}
