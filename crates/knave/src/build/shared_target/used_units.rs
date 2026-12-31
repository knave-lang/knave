use std::collections::BTreeSet;
use std::time::SystemTime;

use super::crate_fingerprint::CrateFingerprint;
use super::crate_units::CrateUnits;
use super::profile_directory::ProfileDirectory;
use super::program_build::ProgramBuild;
use super::recorded_output::RecordedOutput;
use super::reported_units::ReportedUnits;

pub struct UsedUnits<'u> {
    reported: &'u ReportedUnits,
    last_recorded: &'u RecordedOutput,
    program_build: ProgramBuild<'u>,
}

impl<'u> UsedUnits<'u> {
    pub fn new(
        reported: &'u ReportedUnits,
        last_recorded: &'u RecordedOutput,
        program_build: ProgramBuild<'u>,
    ) -> Self {
        Self {
            reported,
            last_recorded,
            program_build,
        }
    }

    pub fn units_in(&self, profiles: &[ProfileDirectory]) -> CrateUnits {
        let mut units = self.reported.hashed.clone();
        if !self.reported.unhashed_crates.is_empty() {
            self.add_unhashed_units(&mut units, profiles);
        }
        units
    }

    fn add_unhashed_units(&self, units: &mut CrateUnits, profiles: &[ProfileDirectory]) {
        let (unhashed, others): (Vec<_>, Vec<_>) = profiles
            .iter()
            .flat_map(|profile| CrateFingerprint::all_in(profile.path()))
            .partition(|fingerprint| self.is_unhashed(fingerprint));
        let linked = self.units_linked_from(self.known_users(others, profiles), &unhashed);
        let program_start = self
            .has_compiled()
            .then(|| self.program_build.compile_start_in(profiles))
            .flatten();
        for (unhashed_crate, times_compiled) in &self.reported.unhashed_crates {
            let mut candidates: Vec<&CrateFingerprint> = unhashed.iter().collect();
            candidates.retain(|candidate| unhashed_crate.is_compiled_by(candidate));
            let compiled = Self::last_compiled(&candidates, *times_compiled, program_start);
            let used = self.units_of(&candidates, &linked, compiled);
            if *times_compiled == 0 {
                units.fresh.extend(used);
            } else {
                units.other.extend(used);
            }
        }
    }

    fn has_compiled(&self) -> bool {
        self.reported
            .unhashed_crates
            .values()
            .any(|times_compiled| *times_compiled > 0)
    }

    fn is_unhashed(&self, fingerprint: &CrateFingerprint) -> bool {
        self.reported
            .unhashed_crates
            .keys()
            .any(|unhashed_crate| unhashed_crate.package() == fingerprint.package())
    }

    fn known_users(
        &self,
        mut fingerprints: Vec<CrateFingerprint>,
        profiles: &[ProfileDirectory],
    ) -> Vec<CrateFingerprint> {
        let program = self.program_build.units_in(profiles);
        fingerprints.retain(|fingerprint| {
            self.reported.hashed.contains(fingerprint.unit())
                || program.contains(fingerprint.unit())
        });
        fingerprints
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

    fn last_compiled(
        candidates: &[&CrateFingerprint],
        times_compiled: usize,
        program_start: Option<SystemTime>,
    ) -> BTreeSet<String> {
        let mut started: Vec<(SystemTime, &str)> = candidates
            .iter()
            .filter_map(|candidate| Some((candidate.compile_time()?.start(), candidate.unit())))
            .filter(|(start, _)| program_start.is_some_and(|end| *start <= end))
            .collect();
        started.sort_unstable_by(|left, right| right.cmp(left));
        started.truncate(times_compiled);
        started
            .into_iter()
            .map(|(_, unit)| unit.to_string())
            .collect()
    }

    fn units_of(
        &self,
        candidates: &[&CrateFingerprint],
        linked: &BTreeSet<String>,
        mut used: BTreeSet<String>,
    ) -> BTreeSet<String> {
        used.extend(Self::chosen(candidates, |unit| linked.contains(unit)));
        if used.is_empty() {
            return Self::chosen(candidates, |unit| self.last_recorded.holds_unit(unit));
        }
        used
    }

    fn chosen(
        candidates: &[&CrateFingerprint],
        is_used: impl Fn(&str) -> bool,
    ) -> BTreeSet<String> {
        candidates
            .iter()
            .map(|candidate| candidate.unit())
            .filter(|unit| is_used(unit))
            .map(str::to_string)
            .collect()
    }
}
