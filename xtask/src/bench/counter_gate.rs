use super::change::Change;
use super::gated_counters::GatedCounters;
use super::growth_change::GrowthChange;
use super::growth_policy::GrowthPolicy;
use super::growth_policy::accepted_programs::AcceptedPrograms;
use super::growth_policy::growth_gate::GrowthGate;
use super::missing_subject::MissingSubject;
use super::results::{ProgramResult, ResultSet};
use crate::failure::TaskFailure;

pub struct CounterGate<'a> {
    baseline: &'a ResultSet,
    candidate: &'a ResultSet,
    accepted: AcceptedPrograms,
}

impl<'a> CounterGate<'a> {
    pub const NO_BASELINE_COUNTERS: &'static str =
        "The base has no counters, so no counter is checked for growth.\n";

    pub fn new(baseline: &'a ResultSet, candidate: &'a ResultSet, accepted: Vec<String>) -> Self {
        Self {
            baseline,
            candidate,
            accepted: AcceptedPrograms::new(Self::POLICY, accepted),
        }
    }

    pub fn check(&self) -> Result<String, TaskFailure> {
        if !self.baseline_has_counters() {
            return Ok(Self::NO_BASELINE_COUNTERS.to_string());
        }
        GrowthGate::check(self)
    }

    pub fn baseline_has_counters(&self) -> bool {
        self.baseline
            .programs()
            .iter()
            .any(|result| !result.counters.is_empty())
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
    const POLICY: &'static GrowthPolicy = &GrowthPolicy::COUNTERS;

    fn compared_results(&self) -> [&'a ResultSet; 2] {
        [self.baseline, self.candidate]
    }

    fn accepted(&self) -> &AcceptedPrograms {
        &self.accepted
    }

    fn changes_of(
        &self,
        baseline: &'a ProgramResult,
        candidate: &'a ProgramResult,
    ) -> Vec<GrowthChange<'a>> {
        GatedCounters::NAMES
            .into_iter()
            .filter_map(|counter| Self::compare(counter, baseline, candidate))
            .collect()
    }

    fn missing_of(
        &self,
        baseline: &'a ProgramResult,
        candidate: &'a ProgramResult,
    ) -> Vec<MissingSubject<'a>> {
        GatedCounters::NAMES
            .into_iter()
            .filter(|counter| {
                baseline.counters.contains_key(*counter)
                    && !candidate.counters.contains_key(*counter)
            })
            .map(|counter| MissingSubject::new(&candidate.program, counter))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bench::growth_finding::GrowthFinding;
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
            let accepted = accepted.iter().map(|program| program.to_string()).collect();
            CounterGate::new(baseline, candidate, accepted).check()
        }

        fn rises(baseline: &ResultSet, candidate: &ResultSet) -> Vec<String> {
            CounterGate::new(baseline, candidate, Vec::new())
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
        let gate = CounterGate::new(&baseline, &candidate, Vec::new());
        assert!(!gate.baseline_has_counters());
        assert!(CounterGate::new(&candidate, &baseline, Vec::new()).baseline_has_counters());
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
    fn a_trailer_for_the_emit_run_accepts_no_rise_of_the_lint_run() {
        let failure = GateFixture::check(
            &GateFixture::results("warehouse:lint", 1_000),
            &GateFixture::results("warehouse:lint", 1_011),
            &["warehouse"],
        )
        .unwrap_err();
        assert!(
            failure.to_string().contains(
                "- `warehouse:lint` `allocator.allocated_bytes`: 1,000 to 1,011 (+1.10%)"
            )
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
    fn a_trailer_does_not_accept_a_missing_gated_counter() {
        let checked = GateFixture::check(
            &GateFixture::results("warehouse", 1_000),
            &GateFixture::uncounted("warehouse"),
            &["warehouse"],
        );
        assert!(checked.is_err());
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
