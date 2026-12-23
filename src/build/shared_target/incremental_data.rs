use std::path::{Path, PathBuf};

use super::directory_entries::DirectoryEntries;
use super::program_name::ProgramName;
use crate::build::build_plan::BuildPlan;

pub struct IncrementalData {
    path: PathBuf,
    name: String,
}

impl IncrementalData {
    const DIRECTORY: &str = "incremental";

    pub fn all_in(profile_directory: &Path) -> Vec<Self> {
        DirectoryEntries::of(&Self::directory_in(profile_directory))
            .into_iter()
            .map(|path| Self {
                name: DirectoryEntries::name_of(&path),
                path,
            })
            .collect()
    }

    pub fn directory_in(profile_directory: &Path) -> PathBuf {
        profile_directory.join(Self::DIRECTORY)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn crate_name(&self) -> &str {
        self.name
            .rsplit_once('-')
            .map_or(&self.name, |(crate_name, _)| crate_name)
    }

    pub fn programs(&self, profile: &str) -> Vec<String> {
        if profile == BuildPlan::DEBUG_DIRECTORY {
            return Vec::new();
        }
        ProgramName::all_that_wrote(profile, self.crate_name())
    }
}
