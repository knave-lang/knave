use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

use super::compile_time::CompileTime;
use super::directory_entries::DirectoryEntries;
use super::fingerprint_hash::FingerprintHash;
use super::output_name::OutputName;
use super::shared_path::SharedPath;
use crate::build::target_crate_name::TargetCrateName;

pub struct CrateFingerprint {
    path: PathBuf,
    package: String,
    unit: String,
}

impl CrateFingerprint {
    pub const DIRECTORY: &str = ".fingerprint";
    const CRATE_FILE_PREFIXES: [&str; 2] = ["dep-lib-", "dep-build-script-"];
    const DETAILS_EXTENSION: &str = "json";
    const DEPENDENCIES: &str = "deps";
    const HASH_OF_DEPENDENCY: usize = 3;

    pub fn all_in(profile_directory: &Path) -> Vec<Self> {
        DirectoryEntries::of(&profile_directory.join(Self::DIRECTORY))
            .into_iter()
            .filter_map(Self::at)
            .collect()
    }

    fn at(path: PathBuf) -> Option<Self> {
        let folder = SharedPath::name_of(&path);
        let name = OutputName::parse(&folder)?;
        Some(Self {
            package: name.stem().to_string(),
            unit: name.unit().to_string(),
            path,
        })
    }

    pub fn package(&self) -> &str {
        &self.package
    }

    pub fn unit(&self) -> &str {
        &self.unit
    }

    pub fn compile_time(&self) -> Option<CompileTime<'_>> {
        CompileTime::in_fingerprint(&self.path)
    }

    pub fn crate_names(&self) -> BTreeSet<TargetCrateName> {
        DirectoryEntries::of(&self.path)
            .iter()
            .map(|file| SharedPath::name_of(file))
            .filter_map(|file| {
                Self::CRATE_FILE_PREFIXES
                    .iter()
                    .find_map(|prefix| file.strip_prefix(prefix))
                    .map(TargetCrateName::of)
            })
            .collect()
    }

    pub fn has_hash_in(&self, hashes: &BTreeSet<u64>) -> bool {
        DirectoryEntries::of(&self.path)
            .iter()
            .filter_map(|file| FingerprintHash::in_file(file))
            .any(|hash| hashes.contains(&hash))
    }

    pub fn dependency_hashes(&self) -> BTreeSet<u64> {
        let mut files = DirectoryEntries::of(&self.path);
        files.retain(|file| {
            file.extension()
                .is_some_and(|it| it == Self::DETAILS_EXTENSION)
        });
        files
            .iter()
            .filter_map(|file| serde_json::from_str::<Value>(&fs::read_to_string(file).ok()?).ok())
            .flat_map(|details| Self::hashes_of_dependencies(&details))
            .collect()
    }

    fn hashes_of_dependencies(details: &Value) -> Vec<u64> {
        let dependencies = details[Self::DEPENDENCIES].as_array().into_iter().flatten();
        dependencies
            .filter_map(|dependency| dependency[Self::HASH_OF_DEPENDENCY].as_u64())
            .collect()
    }
}
