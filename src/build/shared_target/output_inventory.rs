use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::time::Duration;

use super::directory_entries::DirectoryEntries;
use super::incremental_data::IncrementalData;
use super::output_group::OutputGroup;
use super::output_name::OutputName;
use super::profile_directory::ProfileDirectory;
use super::program_name::ProgramName;
use super::program_record::ProgramRecord;

#[derive(Default)]
pub struct OutputInventory {
    groups: BTreeMap<String, OutputGroup>,
    keys_by_program: BTreeMap<String, BTreeSet<String>>,
    incremental_keys: BTreeSet<String>,
    temporary_keys: BTreeSet<String>,
}

impl OutputInventory {
    pub fn of(profiles: &[ProfileDirectory], records: &[ProgramRecord]) -> Self {
        let recorded = records.iter().flat_map(Self::recorded_keys).collect();
        let mut inventory = Self::default();
        for profile in profiles {
            inventory.add_profile(profile, &recorded);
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
        Self::recorded_keys(record)
            .filter(|key| self.groups.contains_key(key))
            .collect()
    }

    fn recorded_keys(record: &ProgramRecord) -> impl Iterator<Item = String> {
        record
            .output_names()
            .iter()
            .map(|name| Self::key(ProgramName::profile_of(record.program()), name))
    }

    pub fn is_incremental(&self, key: &str) -> bool {
        self.incremental_keys.contains(key)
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

    fn add_profile(&mut self, profile: &ProfileDirectory, recorded: &BTreeSet<String>) {
        let profile_name = profile.name();
        for path in profile.units() {
            self.add_unit(&profile_name, path);
        }
        for path in profile.copied_files() {
            self.add_copied_file(&profile_name, path);
        }
        for path in profile.compiler_temporaries() {
            self.add_temporary(path);
        }
        for data in IncrementalData::all_in(profile.path()) {
            self.add_incremental_data(&profile_name, &data, recorded);
        }
    }

    fn add_unit(&mut self, profile: &str, path: PathBuf) {
        let file_name = DirectoryEntries::name_of(&path);
        if let Some(name) = OutputName::parse(&file_name) {
            let key = Self::key(profile, name.unit());
            self.claim(ProgramName::all_that_wrote(profile, name.stem()), &key);
            self.group(&key).add_whole(path);
        }
    }

    fn add_copied_file(&mut self, profile: &str, path: PathBuf) {
        let file_name = DirectoryEntries::name_of(&path);
        let stem = OutputName::without_extensions(&file_name);
        let programs = ProgramName::all_that_wrote(profile, stem);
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

    fn add_incremental_data(
        &mut self,
        profile: &str,
        data: &IncrementalData,
        recorded: &BTreeSet<String>,
    ) {
        let key = Self::key(profile, data.name());
        let programs = data.programs(profile);
        let path = data.path().to_path_buf();
        if programs.is_empty() && !recorded.contains(&key) {
            self.group(&key).add_unmeasured(path);
        } else {
            self.group(&key).add_whole(path);
        }
        self.claim(programs, &key);
        self.incremental_keys.insert(key);
    }

    fn key(profile: &str, output_name: &str) -> String {
        format!("{profile}-{output_name}")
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
