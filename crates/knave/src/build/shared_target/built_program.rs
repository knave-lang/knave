use std::collections::BTreeSet;
use std::path::Path;

use super::profile_directory::ProfileDirectory;
use super::program_files::ProgramFiles;
use super::program_name::ProgramName;

pub struct BuiltProgram<'p> {
    name: &'p ProgramName,
    path: &'p Path,
}

impl<'p> BuiltProgram<'p> {
    pub fn new(name: &'p ProgramName, path: &'p Path) -> Self {
        Self { name, path }
    }

    pub fn units_in(&self, profiles: &[ProfileDirectory]) -> BTreeSet<String> {
        profiles
            .iter()
            .filter(|profile| self.path.starts_with(profile.path()))
            .flat_map(|profile| self.units_among(&ProgramFiles::of(self.name, profile)))
            .collect()
    }

    fn units_among(&self, files: &ProgramFiles) -> BTreeSet<String> {
        let certain = files.written_with(self.path).units();
        if certain.is_empty() {
            return files.units();
        }
        certain
    }
}
