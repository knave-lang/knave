use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use super::directory_entries::DirectoryEntries;
use super::output_name::OutputName;
use super::profile_directory::ProfileDirectory;
use super::shared_path::SharedPath;
use crate::build::target_crate_name::TargetCrateName;

pub struct BuiltProgram<'p> {
    path: &'p Path,
    crate_name: TargetCrateName,
}

impl<'p> BuiltProgram<'p> {
    pub fn new(path: &'p Path) -> Self {
        let file_name = SharedPath::name_of(path);
        Self {
            path,
            crate_name: TargetCrateName::of(OutputName::without_extensions(&file_name)),
        }
    }

    pub fn units(&self) -> BTreeSet<String> {
        let sources = self.possible_sources();
        let written = SharedPath::modified(self.path);
        let (current, older): (Vec<_>, Vec<_>) = sources
            .into_iter()
            .partition(|source| SharedPath::modified(source) == written);
        let certain = Self::units_of(&current);
        if certain.is_empty() {
            return Self::units_of(&older);
        }
        certain
    }

    fn possible_sources(&self) -> Vec<PathBuf> {
        let mut files = DirectoryEntries::of(&self.path.with_file_name(ProfileDirectory::CRATES));
        files.retain(|file| {
            OutputName::parse(&SharedPath::name_of(file))
                .is_some_and(|name| TargetCrateName::of(name.stem()) == self.crate_name)
        });
        files
    }

    fn units_of(files: &[PathBuf]) -> BTreeSet<String> {
        files
            .iter()
            .filter_map(|file| OutputName::unit_of(file))
            .map(str::to_string)
            .collect()
    }
}
