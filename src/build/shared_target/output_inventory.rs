use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::time::Duration;

use super::directory_entries::DirectoryEntries;
use super::incremental_data::IncrementalData;
use super::output_group::OutputGroup;
use super::output_name::OutputName;
use super::profile_directory::ProfileDirectory;
use super::program_record::ProgramRecord;

#[derive(Default)]
pub struct OutputInventory {
    groups: BTreeMap<String, OutputGroup>,
    keys_by_program: BTreeMap<String, BTreeSet<String>>,
    keys_by_package: BTreeMap<String, BTreeSet<String>>,
    incremental_keys_by_unit: BTreeMap<String, BTreeSet<String>>,
    temporary_keys: BTreeSet<String>,
}

impl OutputInventory {
    pub fn of(profiles: &[ProfileDirectory]) -> Self {
        let mut inventory = Self::default();
        for profile in profiles {
            inventory.add_profile(profile);
        }
        inventory
    }

    pub fn groups(&self) -> impl Iterator<Item = (&String, &OutputGroup)> {
        self.groups.iter()
    }

    pub fn program_keys(&self, record: &ProgramRecord) -> BTreeSet<String> {
        self.keys_by_program
            .get(record.program())
            .cloned()
            .unwrap_or_default()
    }

    pub fn dependency_keys(&self, record: &ProgramRecord) -> BTreeSet<String> {
        record
            .units()
            .iter()
            .flat_map(|unit| self.keys_of_unit(unit))
            .cloned()
            .collect()
    }

    fn keys_of_unit<'k>(&'k self, unit: &'k String) -> Vec<&'k String> {
        if self.groups.contains_key(unit) {
            return vec![unit];
        }
        self.keys_by_package
            .get(unit)
            .into_iter()
            .flatten()
            .collect()
    }

    pub fn incremental_keys(&self, units: &BTreeSet<String>) -> BTreeSet<String> {
        units
            .iter()
            .filter_map(|unit| self.incremental_keys_by_unit.get(unit))
            .flatten()
            .cloned()
            .collect()
    }

    pub fn temporary_keys_younger_than(&self, age: Duration) -> BTreeSet<String> {
        self.temporary_keys
            .iter()
            .filter(|key| !self.groups[*key].is_older_than(age))
            .cloned()
            .collect()
    }

    pub fn bytes<'k>(&self, keys: impl IntoIterator<Item = &'k String>) -> u64 {
        keys.into_iter()
            .filter_map(|key| self.groups.get(key))
            .map(OutputGroup::bytes)
            .sum()
    }

    fn add_profile(&mut self, profile: &ProfileDirectory) {
        let profile_name = DirectoryEntries::name_of(profile.path());
        for path in profile.units() {
            self.add_unit(&profile_name, path);
        }
        for path in profile.copied_files() {
            self.add_copied_file(&profile_name, path);
        }
        for path in profile.compiler_temporaries() {
            self.add_temporary(path);
        }
        for data in profile.incremental_data() {
            self.add_incremental_data(&profile_name, &data);
        }
    }

    fn add_unit(&mut self, profile: &str, path: PathBuf) {
        let file_name = DirectoryEntries::name_of(&path);
        if let Some(name) = OutputName::parse(&file_name) {
            self.claim(name.programs(profile), name.unit());
            self.keys_by_package
                .entry(name.stem().to_string())
                .or_default()
                .insert(name.unit().to_string());
            self.group(name.unit()).add_whole(path);
        }
    }

    fn add_copied_file(&mut self, profile: &str, path: PathBuf) {
        let programs = OutputName::copied_programs(profile, &DirectoryEntries::name_of(&path));
        if !programs.is_empty() {
            let key = path.to_string_lossy().into_owned();
            self.claim(programs, &key);
            self.group(&key).add_whole(path);
        }
    }

    fn add_temporary(&mut self, path: PathBuf) {
        let key = path.to_string_lossy().into_owned();
        self.group(&key).add_whole(path);
        self.temporary_keys.insert(key);
    }

    fn add_incremental_data(&mut self, profile: &str, data: &IncrementalData) {
        let key = data.path().to_string_lossy().into_owned();
        let programs = data.programs(profile);
        if programs.is_empty() && data.unit().is_none() {
            return self.group(&key).add_unmeasured(data.path().to_path_buf());
        }
        self.group(&key).add_whole(data.path().to_path_buf());
        self.claim(programs, &key);
        if let Some(unit) = data.unit() {
            let keys = self.incremental_keys_by_unit.entry(unit.to_string());
            keys.or_default().insert(key);
        }
    }

    fn claim(&mut self, programs: Vec<String>, key: &str) {
        for program in programs {
            let keys = self.keys_by_program.entry(program).or_default();
            keys.insert(key.to_string());
        }
    }

    fn group(&mut self, key: &str) -> &mut OutputGroup {
        self.groups.entry(key.to_string()).or_default()
    }
}
