use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::time::Duration;

use super::incremental_data::IncrementalData;
use super::output_group::OutputGroup;
use super::output_key::OutputKey;
use super::output_name::OutputName;
use super::profile_directory::ProfileDirectory;
use super::program_name::ProgramName;
use super::program_record::ProgramRecord;
use super::shared_path::SharedPath;
use crate::build::target_crate_name::TargetCrateName;

#[derive(Default)]
pub struct OutputInventory {
    groups: BTreeMap<OutputKey, OutputGroup>,
    keys_by_program: BTreeMap<ProgramName, BTreeSet<OutputKey>>,
    incremental_keys: BTreeSet<OutputKey>,
    temporary_keys: BTreeSet<OutputKey>,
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

    pub fn groups(&self) -> impl Iterator<Item = (&OutputKey, &OutputGroup)> {
        self.groups.iter()
    }

    pub fn program_keys(&self, record: &ProgramRecord) -> BTreeSet<OutputKey> {
        self.keys_by_program
            .get(record.program())
            .cloned()
            .unwrap_or_default()
    }

    pub fn dependency_keys(&self, record: &ProgramRecord) -> BTreeSet<OutputKey> {
        Self::recorded_keys(record)
            .filter(|key| self.groups.contains_key(key))
            .collect()
    }

    fn recorded_keys(record: &ProgramRecord) -> impl Iterator<Item = OutputKey> {
        record
            .output_names()
            .iter()
            .map(|name| OutputKey::named(record.program().profile(), name))
    }

    pub fn is_incremental(&self, key: &OutputKey) -> bool {
        self.incremental_keys.contains(key)
    }

    pub fn temporary_keys_younger_than(&self, age: Duration) -> BTreeSet<OutputKey> {
        self.temporary_keys
            .iter()
            .filter(|key| !self.groups[*key].is_older_than(age))
            .cloned()
            .collect()
    }

    pub fn bytes<'k>(&self, keys: impl IntoIterator<Item = &'k OutputKey>) -> u64 {
        keys.into_iter()
            .filter_map(|key| self.groups.get(key))
            .map(OutputGroup::bytes)
            .sum()
    }

    fn add_profile(&mut self, profile: &ProfileDirectory, recorded: &BTreeSet<OutputKey>) {
        let profile_name = profile.name();
        for path in profile.output_paths() {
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
        let file_name = SharedPath::name_of(&path);
        if let Some(name) = OutputName::parse(&file_name) {
            let key = OutputKey::named(profile, name.unit());
            self.claim(
                ProgramName::all_that_wrote(profile, TargetCrateName::of(name.stem())),
                &key,
            );
            self.group(&key).add_whole(path);
        }
    }

    fn add_copied_file(&mut self, profile: &str, path: PathBuf) {
        let file_name = SharedPath::name_of(&path);
        let stem = OutputName::without_extensions(&file_name);
        let programs = ProgramName::all_that_wrote(profile, TargetCrateName::of(stem));
        if !programs.is_empty() {
            let key = OutputKey::Path(path.clone());
            self.claim(programs, &key);
            self.group(&key).add_whole(path);
        }
    }

    fn add_temporary(&mut self, path: PathBuf) {
        let key = OutputKey::Path(path.clone());
        self.group(&key).add_whole(path);
        self.temporary_keys.insert(key);
    }

    fn add_incremental_data(
        &mut self,
        profile: &str,
        data: &IncrementalData,
        recorded: &BTreeSet<OutputKey>,
    ) {
        let key = OutputKey::named(profile, data.name());
        let programs = data.programs_that_keep_it(profile);
        let path = data.path().to_path_buf();
        if programs.is_empty() && !recorded.contains(&key) {
            self.group(&key).add_unmeasured(path);
        } else {
            self.group(&key).add_whole(path);
        }
        self.claim(programs, &key);
        self.incremental_keys.insert(key);
    }

    fn claim(&mut self, programs: Vec<ProgramName>, key: &OutputKey) {
        for program in programs {
            let keys = self.keys_by_program.entry(program).or_default();
            keys.insert(key.clone());
        }
    }

    fn group(&mut self, key: &OutputKey) -> &mut OutputGroup {
        self.groups.entry(key.clone()).or_default()
    }
}
