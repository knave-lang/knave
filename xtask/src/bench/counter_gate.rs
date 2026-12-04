use super::accepted_programs::AcceptedPrograms;
use super::change::Change;
use super::gated_counters::GatedCounters;
use super::growth_change::GrowthChange;
use super::growth_gate::GrowthGate;
use super::growth_policy::GrowthPolicy;
use super::missing_subject::MissingSubject;
use super::results::{ProgramResult, ResultSet};
use crate::failure::TaskFailure;

pub struct CounterGate<'a> {
    baseline: &'a ResultSet,
    candidate: &'a ResultSet,
}

impl<'a> CounterGate<'a> {
    pub const NO_BASELINE_COUNTERS: &'static str =
        "The base has no counters, so no counter is checked for growth.\n";

    pub fn new(baseline: &'a ResultSet, candidate: &'a ResultSet) -> Self {
        Self {
            baseline,
            candidate,
        }
    }

    pub fn check(&self, accepted: &AcceptedPrograms) -> Result<String, TaskFailure> {
        if !self.baseline_has_counters() {
            return Ok(Self::NO_BASELINE_COUNTERS.to_string());
        }
        self.require_gated_counters()?;
        self.verdict(accepted)
    }

    fn require_gated_counters(&self) -> Result<(), TaskFailure> {
        match self.missing_gated_counter() {
            Some(missing) => Err(TaskFailure::subject_missing(&missing)),
            None => Ok(()),
        }
    }

    pub fn missing_gated_counter(&self) -> Option<MissingSubject<'a>> {
        self.candidate.programs().iter().find_map(|candidate| {
            let baseline = self.baseline.find(&candidate.program)?;
            GatedCounters::NAMES
                .into_iter()
                .find(|counter| {
                    baseline.counters.contains_key(*counter)
                        && !candidate.counters.contains_key(*counter)
                })
                .map(|counter| MissingSubject::new(&candidate.program, counter))
        })
    }

    pub fn baseline_has_counters(&self) -> bool {
        self.baseline
            .programs()
            .iter()
            .any(|result| !result.counters.is_empty())
    }

    fn changes_of(&self, candidate: &'a ProgramResult) -> Vec<GrowthChange<'a>> {
        let Some(baseline) = self.baseline.find(&candidate.program) else {
            return Vec::new();
        };
        GatedCounters::NAMES
            .into_iter()
            .filter_map(|counter| Self::compare(counter, baseline, candidate))
            .collect()
    }

    fn compare(
        counter: &'static str,
        baseline: &ProgramResult,
        candidate: &'a ProgramResult,
    ) -> Option<GrowthChange<'a>> {
        let change = Change::new(
            *baseline.counters.get(counter)?,
            *candidate.counters.get(counter)?,
        );
        Some(GrowthChange::new(&candidate.program, counter, change))
    }
}

impl<'a> GrowthGate<'a> for CounterGate<'a> {
    fn policy(&self) -> &'static GrowthPolicy {
        &GrowthPolicy::COUNTERS
    }

    fn changes(&self) -> Vec<GrowthChange<'a>> {
        self.candidate
            .programs()
            .iter()
            .flat_map(|candidate| self.changes_of(candidate))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bench::results::Counters;

    struct GateFixture;

    impl GateFixture {
        const ALLOCATED_BYTES: &'static str = "allocator.allocated_bytes";
        const ALLOCATIONS: &'static str = "allocator.allocations";

        fn results(program: &str, allocated_bytes: u64) -> ResultSet {
            Self::counted(program, Self::ALLOCATED_BYTES, allocated_bytes)
        }

        fn allocations(program: &str, allocations: u64) -> ResultSet {
            Self::counted(program, Self::ALLOCATIONS, allocations)
        }

        fn counted(program: &str, counter: &str, count: u64) -> ResultSet {
            ResultSet::new(vec![Self::program(
                program,
                Counters::from([(counter.to_string(), count)]),
            )])
        }

        fn uncounted(program: &str) -> ResultSet {
            ResultSet::new(vec![Self::program(program, Counters::new())])
        }

        fn program(program: &str, counters: Counters) -> ProgramResult {
            ProgramResult {
                program: program.to_string(),
                measurement: None,
                counters,
            }
        }

        fn check(
            baseline: &ResultSet,
            candidate: &ResultSet,
            accepted: &[&str],
        ) -> Result<String, TaskFailure> {
            let accepted =
                AcceptedPrograms::new(accepted.iter().map(|program| program.to_string()));
            CounterGate::new(baseline, candidate).check(&accepted)
        }

        fn rises(baseline: &ResultSet, candidate: &ResultSet) -> Vec<String> {
            CounterGate::new(baseline, candidate)
                .rises()
                .iter()
                .map(GrowthChange::describe)
                .collect()
        }
    }

    #[test]
    fn a_rise_of_exactly_the_tolerance_passes() {
        let rises = GateFixture::rises(
            &GateFixture::results("warehouse", 1_000),
            &GateFixture::results("warehouse", 1_010),
        );
        assert!(rises.is_empty());
    }

    #[test]
    fn a_rise_above_the_tolerance_is_a_rise() {
        let rises = GateFixture::rises(
            &GateFixture::results("warehouse", 1_000),
            &GateFixture::results("warehouse", 1_011),
        );
        assert_eq!(
            rises,
            ["`warehouse` `allocator.allocated_bytes`: 1,000 to 1,011 (+1.10%)"]
        );
    }

    #[test]
    fn a_program_missing_from_the_baseline_has_no_rise() {
        let rises = GateFixture::rises(
            &GateFixture::results("warehouse", 1_000),
            &GateFixture::results("orders", 5_000),
        );
        assert!(rises.is_empty());
    }

    #[test]
    fn a_counter_missing_from_the_baseline_has_no_rise() {
        let rises = GateFixture::rises(
            &GateFixture::uncounted("warehouse"),
            &GateFixture::results("warehouse", 5_000),
        );
        assert!(rises.is_empty());
    }

    #[test]
    fn knows_a_baseline_without_counters() {
        let baseline = GateFixture::uncounted("warehouse");
        let candidate = GateFixture::results("warehouse", 5_000);
        let gate = CounterGate::new(&baseline, &candidate);
        assert!(!gate.baseline_has_counters());
        assert!(CounterGate::new(&candidate, &baseline).baseline_has_counters());
    }

    #[test]
    fn the_check_passes_a_rise_of_exactly_the_tolerance() {
        let checked = GateFixture::check(
            &GateFixture::results("warehouse", 1_000),
            &GateFixture::results("warehouse", 1_010),
            &[],
        );
        assert!(checked.is_ok());
    }

    #[test]
    fn the_check_fails_a_rise_above_the_tolerance() {
        let failure = GateFixture::check(
            &GateFixture::results("warehouse", 1_000),
            &GateFixture::results("warehouse", 1_011),
            &["orders"],
        )
        .unwrap_err();
        assert!(
            failure
                .to_string()
                .contains("- `warehouse` `allocator.allocated_bytes`: 1,000 to 1,011 (+1.10%)")
        );
    }

    #[test]
    fn the_failure_lists_each_unaccepted_rise_under_the_counters_trailer() {
        let failure = GateFixture::check(
            &GateFixture::results("warehouse", 1_000),
            &GateFixture::results("warehouse", 1_011),
            &[],
        )
        .unwrap_err();
        assert_eq!(
            failure.to_string(),
            "these counters rose more than 1%, and no `Counters-Accepted:` trailer names their \
             program:\n- `warehouse` `allocator.allocated_bytes`: 1,000 to 1,011 (+1.10%)"
        );
    }

    #[test]
    fn the_check_passes_an_accepted_rise() {
        let checked = GateFixture::check(
            &GateFixture::results("warehouse", 1_000),
            &GateFixture::results("warehouse", 2_000),
            &["warehouse"],
        );
        assert!(checked.is_ok());
    }

    #[test]
    fn the_check_passes_a_fall() {
        let checked = GateFixture::check(
            &GateFixture::results("warehouse", 1_000),
            &GateFixture::results("warehouse", 500),
            &[],
        );
        assert!(checked.is_ok());
    }

    #[test]
    fn the_check_passes_a_new_program() {
        let checked = GateFixture::check(
            &GateFixture::results("warehouse", 1_000),
            &GateFixture::results("orders", 9_000),
            &[],
        );
        assert!(checked.is_ok());
    }

    #[test]
    fn the_check_passes_a_baseline_without_counters_and_says_so() {
        let checked = GateFixture::check(
            &GateFixture::uncounted("warehouse"),
            &GateFixture::results("warehouse", 9_000),
            &[],
        );
        assert_eq!(checked.unwrap(), CounterGate::NO_BASELINE_COUNTERS);
    }

    #[test]
    fn the_check_fails_a_candidate_without_a_gated_counter_of_the_baseline() {
        let failure = GateFixture::check(
            &GateFixture::results("warehouse", 1_000),
            &GateFixture::uncounted("warehouse"),
            &[],
        )
        .unwrap_err();
        let message = failure.to_string();
        assert!(message.contains("`warehouse`"), "{message}");
        assert!(message.contains("`allocator.allocated_bytes`"), "{message}");
    }

    #[test]
    fn the_check_fails_a_rise_in_allocations_above_the_tolerance() {
        let message = GateFixture::check(
            &GateFixture::allocations("warehouse", 1_000),
            &GateFixture::allocations("warehouse", 1_011),
            &["orders"],
        )
        .err()
        .map(|failure| failure.to_string())
        .unwrap_or_default();
        assert!(
            message.contains("- `warehouse` `allocator.allocations`: 1,000 to 1,011 (+1.10%)"),
            "{message}"
        );
    }

    #[test]
    fn the_check_passes_an_accepted_rise_in_allocations() {
        let checked = GateFixture::check(
            &GateFixture::allocations("warehouse", 1_000),
            &GateFixture::allocations("warehouse", 1_011),
            &["warehouse"],
        );
        assert!(checked.is_ok());
    }

    #[test]
    fn the_check_passes_a_rise_in_allocations_of_exactly_the_tolerance() {
        let checked = GateFixture::check(
            &GateFixture::allocations("warehouse", 1_000),
            &GateFixture::allocations("warehouse", 1_010),
            &[],
        );
        assert!(checked.is_ok());
    }

    #[test]
    fn the_check_passes_a_rise_in_allocations_under_the_tolerance() {
        let checked = GateFixture::check(
            &GateFixture::allocations("warehouse", 1_000),
            &GateFixture::allocations("warehouse", 1_005),
            &[],
        );
        assert!(checked.is_ok());
    }

    #[test]
    fn the_check_passes_a_fall_in_allocations() {
        let checked = GateFixture::check(
            &GateFixture::allocations("warehouse", 1_000),
            &GateFixture::allocations("warehouse", 500),
            &[],
        );
        assert!(checked.is_ok());
    }
}
