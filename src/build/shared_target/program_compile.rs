use std::collections::BTreeSet;
use std::time::SystemTime;

use super::crate_fingerprint::CrateFingerprint;
use super::directory_entries::DirectoryEntries;
use super::output_name::OutputName;
use super::profile_directory::ProfileDirectory;
use super::program_name::ProgramName;
use super::shared_path::SharedPath;
use crate::build::target_crate_name::TargetCrateName;

pub struct ProgramCompile<'c> {
    program: &'c ProgramName,
    build_start: Option<SystemTime>,
}

impl<'c> ProgramCompile<'c> {
    pub fn new(program: &'c ProgramName, build_start: Option<SystemTime>) -> Self {
        Self {
            program,
            build_start,
        }
    }

    pub fn start_in(&self, profiles: &[ProfileDirectory]) -> Option<SystemTime> {
        let build_start = self.build_start?;
        profiles
            .iter()
            .flat_map(|profile| self.starts_in(profile))
            .filter(|start| *start >= build_start)
            .max()
    }

    fn starts_in(&self, profile: &ProfileDirectory) -> Vec<SystemTime> {
        let units = self.units_in(profile);
        CrateFingerprint::all_in(profile.path())
            .iter()
            .filter(|fingerprint| units.contains(fingerprint.unit()))
            .filter_map(CrateFingerprint::compile_time)
            .map(|time| time.start())
            .collect()
    }

    fn units_in(&self, profile: &ProfileDirectory) -> BTreeSet<String> {
        let profile_name = profile.name();
        DirectoryEntries::of(&profile.path().join(ProfileDirectory::CRATES))
            .iter()
            .map(|file| SharedPath::name_of(file))
            .filter_map(|file| {
                let name = OutputName::parse(&file)?;
                ProgramName::all_that_wrote(&profile_name, TargetCrateName::of(name.stem()))
                    .contains(self.program)
                    .then(|| name.unit().to_string())
            })
            .collect()
    }
}
