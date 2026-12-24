use std::path::{Path, PathBuf};

use super::directory_entries::DirectoryEntries;
use super::program_name::ProgramName;
use super::shared_path::SharedPath;
use crate::build::build_plan::BuildPlan;
use crate::build::target_crate_name::TargetCrateName;

pub struct IncrementalData {
    path: PathBuf,
    name: String,
}

impl IncrementalData {
    const DIRECTORY: &str = "incremental";
    const OBJECT_EXTENSION: &str = "o";

    pub fn all_in(profile_directory: &Path) -> Vec<Self> {
        DirectoryEntries::of(&Self::directory_in(profile_directory))
            .into_iter()
            .map(|path| Self {
                name: SharedPath::name_of(&path),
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

    pub fn crate_name(&self) -> TargetCrateName {
        let crate_name = self.name.rsplit_once('-').map(|(name, _)| name);
        TargetCrateName::of(crate_name.unwrap_or(&self.name))
    }

    pub fn object_name(&self) -> Option<String> {
        DirectoryEntries::of(&self.path)
            .iter()
            .flat_map(|session| DirectoryEntries::of(session))
            .filter(|file| {
                file.extension()
                    .is_some_and(|it| it == Self::OBJECT_EXTENSION)
            })
            .find_map(|file| Some(file.file_stem()?.to_str()?.to_string()))
    }

    pub fn programs(&self, profile: &str) -> Vec<String> {
        if profile == BuildPlan::DEBUG_DIRECTORY {
            return Vec::new();
        }
        ProgramName::all_that_wrote(profile, &self.crate_name().to_string())
    }
}
