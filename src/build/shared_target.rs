mod compiler_temporary;
mod crate_invocations;
mod directory_entries;
mod incremental_data;
mod last_change;
mod output_group;
mod output_inventory;
mod output_name;
mod output_sweep;
mod profile_directory;
mod program_record;
mod program_records;
mod reported_units;
mod sweep_mark;

use std::io;
use std::path::{Path, PathBuf};

pub use output_name::OutputName;
use output_sweep::OutputSweep;
use profile_directory::ProfileDirectory;
pub use program_record::ProgramRecord;
use program_records::ProgramRecords;
pub use reported_units::ReportedUnits;

pub struct SharedTarget {
    root: PathBuf,
    maximum_bytes: u64,
}

impl SharedTarget {
    const MAXIMUM_BYTES: u64 = 10_000_000_000;

    pub fn new(root: PathBuf) -> Self {
        Self {
            root,
            maximum_bytes: Self::MAXIMUM_BYTES,
        }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn start_record(
        &self,
        profile: &str,
        target_name: &str,
        directory: &Path,
    ) -> io::Result<ProgramRecord> {
        let program = OutputName::program(profile, target_name);
        let record = self.records().record_of(&program, directory);
        self.records().save(&record)?;
        Ok(record)
    }

    pub fn finish_record(
        &self,
        mut record: ProgramRecord,
        reported: ReportedUnits,
    ) -> io::Result<()> {
        record.note(reported);
        self.records().save(&record)
    }

    pub fn remove_unused_output(&self, profile: &str, target_name: &str) {
        let profiles = ProfileDirectory::under(&self.root);
        let records = self.records();
        if records.sweep_mark().covers(&profiles, &records.abandoned()) {
            return;
        }
        let Some(_locks) = ProfileDirectory::lock_all(&profiles) else {
            return;
        };
        OutputSweep::new(&profiles, records, self.maximum_bytes)
            .run_keeping(&OutputName::program(profile, target_name));
    }

    fn records(&self) -> ProgramRecords {
        ProgramRecords::under(&self.root)
    }
}

#[cfg(test)]
mod tests;
