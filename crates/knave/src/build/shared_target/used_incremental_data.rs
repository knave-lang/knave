use std::collections::BTreeSet;
use std::time::SystemTime;

use super::crate_fingerprint::CrateFingerprint;
use super::crate_output::CrateOutput;
use super::crate_units::CrateUnits;
use super::incremental_data::IncrementalData;
use super::profile_directory::ProfileDirectory;
use super::recorded_output::RecordedOutput;
use super::shared_path::SharedPath;
use crate::build::target_crate_name::TargetCrateName;

pub struct UsedIncrementalData<'u> {
    path_packages: &'u BTreeSet<String>,
    last_recorded: &'u RecordedOutput,
}

impl<'u> UsedIncrementalData<'u> {
    pub fn new(path_packages: &'u BTreeSet<String>, last_recorded: &'u RecordedOutput) -> Self {
        Self {
            path_packages,
            last_recorded,
        }
    }

    pub fn output_of(&self, units: &CrateUnits, profiles: &[ProfileDirectory]) -> RecordedOutput {
        let mut output = RecordedOutput::default();
        let mut unknown = units.other.clone();
        for unit in &units.fresh {
            match self.last_recorded.data_of(unit) {
                Some(data) => output.add(unit, data.iter().cloned()),
                None => unknown.extend([unit.clone()]),
            }
        }
        unknown.iter().for_each(|unit| output.add(unit, []));
        if !self.path_packages.is_empty() {
            for profile in profiles {
                self.search(&unknown, profile, &mut output);
            }
        }
        output
    }

    fn search(
        &self,
        units: &BTreeSet<String>,
        profile: &ProfileDirectory,
        output: &mut RecordedOutput,
    ) {
        let fingerprints = CrateFingerprint::all_in(profile.path());
        let data = IncrementalData::all_in(profile.path());
        for writer in &fingerprints {
            if units.contains(writer.unit()) && self.path_packages.contains(writer.package()) {
                let crate_names = writer.crate_names();
                let mut written: Vec<&IncrementalData> = data.iter().collect();
                written.retain(|data| crate_names.contains(&data.crate_name()));
                written.retain(|data| Self::may_have_written(writer, data, &fingerprints));
                let found = Self::data_of(writer, written, profile).into_iter();
                output.add(writer.unit(), found.map(|data| data.name().to_string()));
            }
        }
    }

    fn data_of<'d>(
        writer: &CrateFingerprint,
        written: Vec<&'d IncrementalData>,
        profile: &ProfileDirectory,
    ) -> Vec<&'d IncrementalData> {
        if written.len() <= 1 {
            return written;
        }
        let output = CrateOutput::of(profile, writer.unit());
        let mut linked = written.clone();
        linked.retain(|data| output.holds_an_object_of(data));
        if linked.is_empty() { written } else { linked }
    }

    fn may_have_written(
        writer: &CrateFingerprint,
        data: &IncrementalData,
        fingerprints: &[CrateFingerprint],
    ) -> bool {
        let times = writer.compile_time().zip(SharedPath::modified(data.path()));
        times.is_some_and(|(time, written)| {
            let end = time
                .finish()
                .or_else(|| Self::next_start(&data.crate_name(), time.start(), fingerprints));
            time.start() <= written && end.is_none_or(|end| written <= end)
        })
    }

    fn next_start(
        crate_name: &TargetCrateName,
        start: SystemTime,
        fingerprints: &[CrateFingerprint],
    ) -> Option<SystemTime> {
        fingerprints
            .iter()
            .filter(|fingerprint| fingerprint.crate_names().contains(crate_name))
            .filter_map(CrateFingerprint::compile_time)
            .map(|time| time.start())
            .filter(|other| *other > start)
            .min()
    }
}
