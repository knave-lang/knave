use std::collections::BTreeSet;
use std::fs;
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde_json::Value;

use super::directory_entries::DirectoryEntries;
use super::output_name::OutputName;

pub struct CrateFingerprint {
    path: PathBuf,
    package: String,
    unit: String,
}

impl CrateFingerprint {
    pub const DIRECTORY: &str = ".fingerprint";
    const START_MARK: &str = "invoked.timestamp";
    const CRATE_FILE_PREFIXES: [&str; 2] = ["dep-lib-", "dep-build-script-"];
    const DETAILS_EXTENSION: &str = "json";
    const DEPENDENCIES: &str = "deps";
    const HASH_OF_DEPENDENCY: usize = 3;
    const HEXADECIMAL: u32 = 16;

    pub fn all_in(profile_directory: &Path) -> Vec<Self> {
        DirectoryEntries::of(&profile_directory.join(Self::DIRECTORY))
            .into_iter()
            .filter_map(Self::at)
            .collect()
    }

    fn at(path: PathBuf) -> Option<Self> {
        let folder = DirectoryEntries::name_of(&path);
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

    pub fn compile_time(&self) -> Option<RangeInclusive<SystemTime>> {
        let started = DirectoryEntries::modified(&self.path.join(Self::START_MARK))?;
        let finished = DirectoryEntries::of(&self.path)
            .iter()
            .filter_map(|file| DirectoryEntries::modified(file))
            .max()?;
        Some(started..=finished)
    }

    pub fn compiles(&self, crate_name: &str) -> bool {
        DirectoryEntries::of(&self.path)
            .iter()
            .map(|file| DirectoryEntries::name_of(file))
            .any(|file| {
                Self::CRATE_FILE_PREFIXES
                    .iter()
                    .filter_map(|prefix| file.strip_prefix(prefix))
                    .any(|target| target.replace('-', "_") == crate_name)
            })
    }

    pub fn has_hash_in(&self, hashes: &BTreeSet<u64>) -> bool {
        DirectoryEntries::of(&self.path)
            .iter()
            .filter_map(|file| fs::read_to_string(file).ok())
            .filter_map(|text| Self::parse_hash(&text))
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

    fn parse_hash(little_endian: &str) -> Option<u64> {
        u64::from_str_radix(little_endian, Self::HEXADECIMAL)
            .ok()
            .map(u64::swap_bytes)
    }
}
