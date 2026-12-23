use std::collections::BTreeSet;
use std::time::SystemTime;

use super::built_program::BuiltProgram;
use super::crate_fingerprint::CrateFingerprint;
use super::profile_directory::ProfileDirectory;
use super::program_compile::ProgramCompile;
use super::reported_units::ReportedUnits;

pub struct UsedUnits<'u> {
    reported: &'u ReportedUnits,
    last_recorded: &'u BTreeSet<String>,
    program_compile: ProgramCompile<'u>,
}

impl<'u> UsedUnits<'u> {
    pub fn new(
        reported: &'u ReportedUnits,
        last_recorded: &'u BTreeSet<String>,
        program_compile: ProgramCompile<'u>,
    ) -> Self {
        Self {
            reported,
            last_recorded,
            program_compile,
        }
    }

    pub fn names_in(&self, profiles: &[ProfileDirectory]) -> BTreeSet<String> {
        let mut units = self.reported.hashed.clone();
        if !self.reported.compile_counts.is_empty() {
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
        let program_start = self
            .has_compiled()
            .then(|| self.program_compile.start_in(profiles))
            .flatten();
        self.reported
            .compile_counts
            .iter()
            .flat_map(|(unhashed_crate, count)| {
                let mut candidates: Vec<&CrateFingerprint> = unhashed.iter().collect();
                candidates.retain(|candidate| unhashed_crate.is_compiled_by(candidate));
                let compiled = Self::last_compiled(&candidates, *count, program_start);
                self.units_of(&candidates, &linked, compiled)
            })
            .collect()
    }

    fn has_compiled(&self) -> bool {
        self.reported
            .compile_counts
            .values()
            .any(|count| *count > 0)
    }

    fn is_unhashed(&self, fingerprint: &CrateFingerprint) -> bool {
        self.reported
            .compile_counts
            .keys()
            .any(|unhashed_crate| unhashed_crate.package() == fingerprint.package())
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

    fn last_compiled(
        candidates: &[&CrateFingerprint],
        count: usize,
        program_start: Option<SystemTime>,
    ) -> BTreeSet<String> {
        let mut started: Vec<(SystemTime, &str)> = candidates
            .iter()
            .filter_map(|candidate| Some((candidate.compile_time()?.start(), candidate.unit())))
            .filter(|(start, _)| program_start.is_some_and(|end| *start <= end))
            .collect();
        started.sort_unstable_by(|left, right| right.cmp(left));
        started.truncate(count);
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
        used.extend(Self::chosen(candidates, linked));
        if used.is_empty() {
            return Self::chosen(candidates, self.last_recorded);
        }
        used
    }

    fn chosen(candidates: &[&CrateFingerprint], units: &BTreeSet<String>) -> BTreeSet<String> {
        candidates
            .iter()
            .map(|candidate| candidate.unit())
            .filter(|unit| units.contains(*unit))
            .map(str::to_string)
            .collect()
    }
}
