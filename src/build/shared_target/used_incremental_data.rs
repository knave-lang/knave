use std::collections::BTreeSet;
use std::ops::RangeInclusive;
use std::time::SystemTime;

use super::crate_fingerprint::CrateFingerprint;
use super::directory_entries::DirectoryEntries;
use super::incremental_data::IncrementalData;
use super::profile_directory::ProfileDirectory;

pub struct UsedIncrementalData<'u> {
    path_packages: &'u BTreeSet<String>,
    units: &'u BTreeSet<String>,
    build_time: &'u RangeInclusive<SystemTime>,
}

impl<'u> UsedIncrementalData<'u> {
    pub fn new(
        path_packages: &'u BTreeSet<String>,
        units: &'u BTreeSet<String>,
        build_time: &'u RangeInclusive<SystemTime>,
    ) -> Self {
        Self {
            path_packages,
            units,
            build_time,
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
        let mut writers = CrateFingerprint::all_in(profile.path());
        writers.retain(|fingerprint| {
            self.path_packages.contains(fingerprint.package())
                && self.units.contains(fingerprint.unit())
        });
        let mut data = IncrementalData::all_in(profile.path());
        data.retain(|data| writers.iter().any(|writer| self.has_written(writer, data)));
        data.iter().map(|data| data.name().to_string()).collect()
    }

    fn has_written(&self, writer: &CrateFingerprint, data: &IncrementalData) -> bool {
        let Some(written) = DirectoryEntries::modified(data.path()) else {
            return false;
        };
        let was_compiling = || {
            writer
                .compile_time()
                .is_some_and(|time| time.contains(&written))
        };
        writer.compiles(data.crate_name())
            && (self.build_time.contains(&written) || was_compiling())
    }
}
