use std::collections::BTreeSet;
use std::time::Duration;

use super::output_inventory::OutputInventory;
use super::profile_directory::ProfileDirectory;
use super::program_record::ProgramRecord;
use super::program_records::ProgramRecords;

pub struct OutputSweep {
    inventory: OutputInventory,
    records: ProgramRecords,
    maximum_bytes: u64,
    kept: BTreeSet<String>,
    kept_bytes: u64,
    dropped: BTreeSet<String>,
    is_full: bool,
}

impl OutputSweep {
    const UNRECORDED_OUTPUT_AGE: Duration = Duration::from_secs(10 * 60);

    pub fn new(profiles: &[ProfileDirectory], records: ProgramRecords, maximum_bytes: u64) -> Self {
        Self {
            inventory: OutputInventory::of(profiles),
            records,
            maximum_bytes,
            kept: BTreeSet::new(),
            kept_bytes: 0,
            dropped: BTreeSet::new(),
            is_full: false,
        }
    }

    pub fn run(mut self) {
        let (live, abandoned): (Vec<_>, Vec<_>) = self
            .records
            .newest_first()
            .into_iter()
            .partition(|record| record.directory().is_dir());
        live.iter().for_each(|record| self.settle_live(record));
        abandoned
            .iter()
            .for_each(|record| self.settle_abandoned(record));
        self.inventory
            .groups()
            .filter(|(key, _)| !self.kept.contains(*key))
            .filter(|(key, group)| {
                self.dropped.contains(*key) || group.is_older_than(Self::UNRECORDED_OUTPUT_AGE)
            })
            .for_each(|(_, group)| group.remove());
    }

    fn settle_live(&mut self, record: &ProgramRecord) {
        let mut keys = self.inventory.dependency_keys(record);
        keys.extend(self.inventory.program_keys(record));
        if self.fits(&keys) || record.is_building() {
            self.keep(keys);
        } else {
            self.is_full = true;
            self.drop_record(record, keys);
        }
    }

    fn settle_abandoned(&mut self, record: &ProgramRecord) {
        let program = self.inventory.program_keys(record);
        let mut dependencies = self.inventory.dependency_keys(record);
        dependencies.retain(|key| !program.contains(key));
        self.dropped.extend(program);
        if dependencies.is_subset(&self.kept) || !self.fits(&dependencies) {
            self.drop_record(record, dependencies);
        } else {
            self.keep(dependencies);
        }
    }

    fn fits(&self, keys: &BTreeSet<String>) -> bool {
        !self.is_full && self.kept_bytes + self.added_bytes(keys) <= self.maximum_bytes
    }

    fn keep(&mut self, keys: BTreeSet<String>) {
        self.kept_bytes += self.added_bytes(&keys);
        self.kept.extend(keys);
    }

    fn added_bytes(&self, keys: &BTreeSet<String>) -> u64 {
        self.inventory.bytes(keys.difference(&self.kept))
    }

    fn drop_record(&mut self, record: &ProgramRecord, keys: BTreeSet<String>) {
        self.dropped.extend(keys);
        self.records.remove(record);
    }
}
