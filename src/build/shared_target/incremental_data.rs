use std::path::{Path, PathBuf};

use super::directory_entries::DirectoryEntries;
use super::output_name::OutputName;
use crate::build::build_plan::BuildPlan;

pub struct IncrementalData {
    path: PathBuf,
    unit: Option<String>,
}

impl IncrementalData {
    pub fn new(path: PathBuf, unit: Option<String>) -> Self {
        Self { path, unit }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn unit(&self) -> Option<&str> {
        self.unit.as_deref()
    }

    pub fn programs(&self, profile: &str) -> Vec<String> {
        if profile == BuildPlan::DEBUG_DIRECTORY {
            return Vec::new();
        }
        DirectoryEntries::name_of(&self.path)
            .rsplit_once('-')
            .map(|(crate_name, _)| OutputName::copied_programs(profile, crate_name))
            .unwrap_or_default()
    }
}
