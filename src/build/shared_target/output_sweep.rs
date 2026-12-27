use std::collections::BTreeSet;
use std::time::Duration;

use super::output_inventory::OutputInventory;
use super::output_key::OutputKey;
use super::profile_directory::ProfileDirectory;
use super::program_name::ProgramName;
use super::program_record::ProgramRecord;
use super::program_records::ProgramRecords;

pub struct OutputSweep {
    inventory: OutputInventory,
    records: ProgramRecords,
    maximum_bytes: u64,
    kept: BTreeSet<OutputKey>,
    kept_bytes: u64,
    dropped: BTreeSet<OutputKey>,
    settled_abandoned: BTreeSet<ProgramName>,
    is_full: bool,
}

impl OutputSweep {
    const UNRECORDED_OUTPUT_AGE: Duration = Duration::from_secs(10 * 60);

    pub fn new(profiles: &[ProfileDirectory], records: ProgramRecords, maximum_bytes: u64) -> Self {
        Self {
            inventory: OutputInventory::of(profiles, &records.newest_first()),
            records,
            maximum_bytes,
            kept: BTreeSet::new(),
            kept_bytes: 0,
            dropped: BTreeSet::new(),
            settled_abandoned: BTreeSet::new(),
            is_full: false,
        }
    }

    pub fn run_keeping(mut self, program: &ProgramName) {
        self.keep(self.young_temporaries());
        let (next, others): (Vec<_>, Vec<_>) = self
            .records
            .newest_first()
            .into_iter()
            .partition(|record| record.program() == program);
        for record in &next {
            self.keep(self.used_keys(record));
        }
        self.settle_all(others);
        self.remove_unkept();
        if self.leaves_nothing_to_remove_later() {
            self.records.sweep_mark().write(&self.settled_abandoned);
        }
    }

    fn settle_all(&mut self, records: Vec<ProgramRecord>) {
        let (abandoned, live): (Vec<_>, Vec<_>) =
            records.into_iter().partition(ProgramRecord::is_abandoned);
        live.iter().for_each(|record| self.settle_live(record));
        abandoned
            .iter()
            .for_each(|record| self.settle_abandoned(record));
    }

    fn remove_unkept(&self) {
        self.inventory
            .groups()
            .filter(|(key, _)| !self.kept.contains(*key))
            .filter(|(key, group)| {
                self.dropped.contains(*key) || group.is_older_than(Self::UNRECORDED_OUTPUT_AGE)
            })
            .for_each(|(_, group)| group.remove());
    }

    fn leaves_nothing_to_remove_later(&self) -> bool {
        self.kept_bytes <= self.maximum_bytes && !self.is_waiting_for_output_to_age()
    }

    fn is_waiting_for_output_to_age(&self) -> bool {
        let unrecorded = self
            .inventory
            .groups()
            .filter(|(key, _)| !self.kept.contains(*key) && !self.dropped.contains(*key));
        !self.young_temporaries().is_empty()
            || unrecorded
                .map(|(_, group)| group)
                .any(|group| !group.is_older_than(Self::UNRECORDED_OUTPUT_AGE))
    }

    fn young_temporaries(&self) -> BTreeSet<OutputKey> {
        self.inventory
            .temporary_keys_younger_than(Self::UNRECORDED_OUTPUT_AGE)
    }

    fn settle_live(&mut self, record: &ProgramRecord) {
        let keys = self.used_keys(record);
        if self.fits(&keys) || record.is_building() {
            self.keep(keys);
        } else {
            self.is_full = true;
            self.drop_record(record, keys);
        }
    }

    fn settle_abandoned(&mut self, record: &ProgramRecord) {
        let program = self.inventory.program_keys(record);
        let (data, mut dependencies): (BTreeSet<_>, BTreeSet<_>) = self
            .inventory
            .dependency_keys(record)
            .into_iter()
            .partition(|key| self.inventory.is_incremental(key));
        dependencies.retain(|key| !program.contains(key));
        self.dropped.extend(program);
        self.dropped.extend(data);
        if dependencies.is_subset(&self.kept) || !self.fits(&dependencies) {
            self.drop_record(record, dependencies);
        } else {
            self.keep(dependencies);
            self.settled_abandoned.insert(record.program().clone());
        }
    }

    fn used_keys(&self, record: &ProgramRecord) -> BTreeSet<OutputKey> {
        let mut keys = self.inventory.dependency_keys(record);
        keys.extend(self.inventory.program_keys(record));
        keys
    }

    fn fits(&self, keys: &BTreeSet<OutputKey>) -> bool {
        !self.is_full && self.kept_bytes + self.added_bytes(keys) <= self.maximum_bytes
    }

    fn keep(&mut self, keys: BTreeSet<OutputKey>) {
        self.kept_bytes += self.added_bytes(&keys);
        self.kept.extend(keys);
    }

    fn added_bytes(&self, keys: &BTreeSet<OutputKey>) -> u64 {
        self.inventory.bytes(keys.difference(&self.kept))
    }

    fn drop_record(&mut self, record: &ProgramRecord, keys: BTreeSet<OutputKey>) {
        self.dropped.extend(keys);
        self.records.remove(record);
    }
}
