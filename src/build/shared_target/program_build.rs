use std::collections::BTreeSet;
use std::path::Path;
use std::time::SystemTime;

use super::built_program::BuiltProgram;
use super::crate_fingerprint::CrateFingerprint;
use super::profile_directory::ProfileDirectory;
use super::program_files::ProgramFiles;
use super::program_name::ProgramName;

pub struct ProgramBuild<'b> {
    name: &'b ProgramName,
    start: Option<SystemTime>,
    built: Option<&'b Path>,
}

impl<'b> ProgramBuild<'b> {
    pub fn new(name: &'b ProgramName, start: Option<SystemTime>, built: Option<&'b Path>) -> Self {
        Self { name, start, built }
    }

    pub fn units_in(&self, profiles: &[ProfileDirectory]) -> BTreeSet<String> {
        self.built
            .map(|path| BuiltProgram::new(self.name, path).units_in(profiles))
            .unwrap_or_default()
    }

    pub fn compile_start_in(&self, profiles: &[ProfileDirectory]) -> Option<SystemTime> {
        let build_start = self.start?;
        profiles
            .iter()
            .flat_map(|profile| self.compile_starts_in(profile))
            .filter(|start| *start >= build_start)
            .max()
    }

    fn compile_starts_in(&self, profile: &ProfileDirectory) -> Vec<SystemTime> {
        let units = ProgramFiles::of(self.name, profile).units();
        CrateFingerprint::all_in(profile.path())
            .iter()
            .filter(|fingerprint| units.contains(fingerprint.unit()))
            .filter_map(CrateFingerprint::compile_time)
            .map(|time| time.start())
            .collect()
    }
}
