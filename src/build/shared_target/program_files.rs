use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use super::directory_entries::DirectoryEntries;
use super::output_name::OutputName;
use super::profile_directory::ProfileDirectory;
use super::program_name::ProgramName;
use super::shared_path::SharedPath;
use crate::build::target_crate_name::TargetCrateName;

pub struct ProgramFiles {
    paths: Vec<PathBuf>,
}

impl ProgramFiles {
    pub fn of(program: &ProgramName, profile: &ProfileDirectory) -> Self {
        let mut paths = DirectoryEntries::of(&profile.path().join(ProfileDirectory::CRATES));
        paths.retain(|path| {
            OutputName::parse(&SharedPath::name_of(path)).is_some_and(|name| {
                let crate_name = TargetCrateName::of(name.stem());
                ProgramName::all_that_wrote(&profile.name(), crate_name).contains(program)
            })
        });
        Self { paths }
    }

    pub fn written_with(&self, copy: &Path) -> Self {
        let written = SharedPath::modified(copy);
        let mut paths = self.paths.clone();
        paths.retain(|path| SharedPath::modified(path) == written);
        Self { paths }
    }

    pub fn units(&self) -> BTreeSet<String> {
        self.paths
            .iter()
            .filter_map(|path| OutputName::unit_of(path))
            .map(str::to_string)
            .collect()
    }
}
