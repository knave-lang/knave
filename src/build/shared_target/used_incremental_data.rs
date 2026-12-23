use std::collections::BTreeSet;
use std::time::SystemTime;

use super::crate_fingerprint::CrateFingerprint;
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
        let mut writers: Vec<&CrateFingerprint> = fingerprints.iter().collect();
        writers.retain(|fingerprint| {
            self.path_packages.contains(fingerprint.package())
                && self.units.contains(fingerprint.unit())
        });
        let mut data = IncrementalData::all_in(profile.path());
        data.retain(|data| {
            writers
                .iter()
                .any(|writer| Self::has_written(writer, data, &fingerprints))
        });
        data.iter().map(|data| data.name().to_string()).collect()
    }

    fn has_written(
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
