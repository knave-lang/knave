mod built_program;
mod compile_time;
mod compiler_temporary;
mod crate_fingerprint;
mod crate_output;
mod directory_entries;
mod fingerprint_hash;
mod incremental_data;
mod last_change;
mod output_group;
mod output_inventory;
mod output_key;
mod output_name;
mod output_sweep;
mod profile_directory;
mod program_build;
mod program_files;
mod program_name;
mod program_record;
mod program_records;
mod reported_units;
mod shared_path;
mod sweep_mark;
mod unhashed_crate;
mod used_incremental_data;
mod used_units;

use std::collections::BTreeSet;
use std::io;
use std::path::{Path, PathBuf};

pub use output_name::OutputName;
use output_sweep::OutputSweep;
use profile_directory::ProfileDirectory;
use program_build::ProgramBuild;
use program_name::ProgramName;
pub use program_record::ProgramRecord;
use program_records::ProgramRecords;
pub use reported_units::ReportedUnits;
pub use unhashed_crate::UnhashedCrate;
use used_incremental_data::UsedIncrementalData;
use used_units::UsedUnits;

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
        let program = ProgramName::of(profile, target_name);
        let record = self.records().record_of(&program, directory);
        self.records().save(&record)?;
        Ok(record)
    }

    pub fn finish_record(
        &self,
        mut record: ProgramRecord,
        reported: &ReportedUnits,
        built: Option<&Path>,
    ) -> io::Result<()> {
        let mut names = self.names_of_used_output(&record, reported, built);
        if built.is_none() {
            names.extend(record.output_names().iter().cloned());
        }
        record.replace_output_names(names);
        self.records().save(&record)
    }

    fn names_of_used_output(
        &self,
        record: &ProgramRecord,
        reported: &ReportedUnits,
        built: Option<&Path>,
    ) -> BTreeSet<String> {
        let build_start = self.records().time_of(record);
        let program_build = ProgramBuild::new(record.program(), build_start, built);
        let mut profiles = ProfileDirectory::under(&self.root);
        profiles.retain(|profile| profile.name() == record.program().profile());
        let mut names =
            UsedUnits::new(reported, record.output_names(), program_build).names_in(&profiles);
        let data = UsedIncrementalData::new(&reported.path_packages, &names).names_in(&profiles);
        names.extend(data);
        names
    }

    pub fn remove_unused_output(&self, profile: &str, target_name: &str) {
        let profiles = ProfileDirectory::under(&self.root);
        let records = self.records();
        if records
            .sweep_mark()
            .covers(&profiles, &Self::abandoned_programs(&records))
        {
            return;
        }
        let Some(_locks) = ProfileDirectory::lock_all(&profiles) else {
            return;
        };
        OutputSweep::new(&profiles, records, self.maximum_bytes)
            .run_keeping(&ProgramName::of(profile, target_name));
    }

    fn abandoned_programs(records: &ProgramRecords) -> BTreeSet<ProgramName> {
        records
            .newest_first()
            .iter()
            .filter(|record| record.is_abandoned())
            .map(|record| record.program().clone())
            .collect()
    }

    fn records(&self) -> ProgramRecords {
        ProgramRecords::under(&self.root)
    }
}

#[cfg(test)]
mod tests;
