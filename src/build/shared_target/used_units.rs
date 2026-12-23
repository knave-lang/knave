use std::collections::BTreeSet;
use std::ops::RangeInclusive;
use std::time::SystemTime;

use super::built_program::BuiltProgram;
use super::crate_fingerprint::CrateFingerprint;
use super::profile_directory::ProfileDirectory;
use super::reported_units::ReportedUnits;

pub struct UsedUnits<'u> {
    reported: &'u ReportedUnits,
    last_recorded: &'u BTreeSet<String>,
    build_time: &'u RangeInclusive<SystemTime>,
}

impl<'u> UsedUnits<'u> {
    pub fn new(
        reported: &'u ReportedUnits,
        last_recorded: &'u BTreeSet<String>,
        build_time: &'u RangeInclusive<SystemTime>,
    ) -> Self {
        Self {
            reported,
            last_recorded,
            build_time,
        }
    }

    pub fn names_in(&self, profiles: &[ProfileDirectory]) -> BTreeSet<String> {
        let mut units = self.reported.hashed.clone();
        if !self.reported.unhashed_packages.is_empty() {
            units.extend(self.unhashed_units(profiles));
        }
        units
    }

    fn unhashed_units(&self, profiles: &[ProfileDirectory]) -> BTreeSet<String> {
        let (unhashed, others): (Vec<_>, Vec<_>) = profiles
            .iter()
            .flat_map(|profile| CrateFingerprint::all_in(profile.path()))
            .partition(|fingerprint| self.is_unhashed(fingerprint));
        let linked = self.units_linked_from(self.known_users(others), &unhashed);
        self.reported
            .unhashed_packages
            .iter()
            .flat_map(|package| self.units_of(package, &unhashed, &linked))
            .collect()
    }

    fn is_unhashed(&self, fingerprint: &CrateFingerprint) -> bool {
        self.reported
            .unhashed_packages
            .contains(fingerprint.package())
    }

    fn known_users(&self, mut fingerprints: Vec<CrateFingerprint>) -> Vec<CrateFingerprint> {
        let program = self.program_units();
        fingerprints.retain(|fingerprint| {
            self.reported.hashed.contains(fingerprint.unit())
                || program.contains(fingerprint.unit())
        });
        fingerprints
    }

    fn program_units(&self) -> BTreeSet<String> {
        self.reported
            .built
            .as_deref()
            .map(|path| BuiltProgram::new(path).units())
            .unwrap_or_default()
    }

    fn units_linked_from(
        &self,
        users: Vec<CrateFingerprint>,
        unhashed: &[CrateFingerprint],
    ) -> BTreeSet<String> {
        let mut hashes = Self::dependency_hashes(users.iter());
        let mut linked = BTreeSet::new();
        loop {
            let found: Vec<&CrateFingerprint> = unhashed
                .iter()
                .filter(|used| !linked.contains(used.unit()) && used.has_hash_in(&hashes))
                .collect();
            if found.is_empty() {
                return linked;
            }
            linked.extend(found.iter().map(|used| used.unit().to_string()));
            hashes = Self::dependency_hashes(found.into_iter());
        }
    }

    fn dependency_hashes<'f>(users: impl Iterator<Item = &'f CrateFingerprint>) -> BTreeSet<u64> {
        users
            .flat_map(CrateFingerprint::dependency_hashes)
            .collect()
    }

    fn units_of(
        &self,
        package: &str,
        unhashed: &[CrateFingerprint],
        linked: &BTreeSet<String>,
    ) -> BTreeSet<String> {
        let candidates: Vec<&CrateFingerprint> = unhashed
            .iter()
            .filter(|fingerprint| fingerprint.package() == package)
            .collect();
        let certain = Self::chosen(&candidates, |candidate| {
            linked.contains(candidate.unit()) || self.has_compiled(candidate)
        });
        if !certain.is_empty() {
            return certain;
        }
        Self::chosen(&candidates, |candidate| {
            self.last_recorded.contains(candidate.unit())
        })
    }

    fn has_compiled(&self, fingerprint: &CrateFingerprint) -> bool {
        fingerprint
            .compile_time()
            .is_some_and(|time| self.build_time.contains(time.start()))
    }

    fn chosen(
        candidates: &[&CrateFingerprint],
        is_chosen: impl Fn(&CrateFingerprint) -> bool,
    ) -> BTreeSet<String> {
        candidates
            .iter()
            .filter(|candidate| is_chosen(candidate))
            .map(|candidate| candidate.unit().to_string())
            .collect()
    }
}
