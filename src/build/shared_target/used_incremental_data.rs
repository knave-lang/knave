use std::collections::BTreeSet;
use std::time::SystemTime;

use super::crate_fingerprint::CrateFingerprint;
use super::crate_output::CrateOutput;
use super::directory_entries::DirectoryEntries;
use super::incremental_data::IncrementalData;
use super::profile_directory::ProfileDirectory;

pub struct UsedIncrementalData<'u> {
    path_packages: &'u BTreeSet<String>,
    units: &'u BTreeSet<String>,
}

impl<'u> UsedIncrementalData<'u> {
    pub fn new(path_packages: &'u BTreeSet<String>, units: &'u BTreeSet<String>) -> Self {
        Self {
            path_packages,
            units,
        }
    }

    pub fn names_in(&self, profiles: &[ProfileDirectory]) -> BTreeSet<String> {
        if self.path_packages.is_empty() {
            return BTreeSet::new();
        }
        profiles
            .iter()
            .flat_map(|profile| self.names_in_profile(profile))
            .collect()
    }

    fn names_in_profile(&self, profile: &ProfileDirectory) -> Vec<String> {
        let fingerprints = CrateFingerprint::all_in(profile.path());
        let data = IncrementalData::all_in(profile.path());
        fingerprints
            .iter()
            .filter(|fingerprint| self.is_writer(fingerprint))
            .flat_map(|writer| {
                let mut written: Vec<&IncrementalData> = data.iter().collect();
                written.retain(|data| Self::may_have_written(writer, data, &fingerprints));
                Self::data_of(writer, written, profile)
            })
            .map(|data| data.name().to_string())
            .collect()
    }

    fn is_writer(&self, fingerprint: &CrateFingerprint) -> bool {
        self.path_packages.contains(fingerprint.package())
            && self.units.contains(fingerprint.unit())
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
        if !writer.compiles(data.crate_name()) {
            return false;
        }
        let times = writer
            .compile_time()
            .zip(DirectoryEntries::modified(data.path()));
        times.is_some_and(|(time, written)| {
            let end = time
                .finish()
                .or_else(|| Self::next_start(data.crate_name(), time.start(), fingerprints));
            time.start() <= written && end.is_none_or(|end| written <= end)
        })
    }

    fn next_start(
        crate_name: &str,
        start: SystemTime,
        fingerprints: &[CrateFingerprint],
    ) -> Option<SystemTime> {
        fingerprints
            .iter()
            .filter(|fingerprint| fingerprint.compiles(crate_name))
            .filter_map(CrateFingerprint::compile_time)
            .map(|time| time.start())
            .filter(|other| *other > start)
            .min()
    }
}
