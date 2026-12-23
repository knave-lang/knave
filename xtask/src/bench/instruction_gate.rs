use super::growth_change::GrowthChange;
use super::growth_policy::GrowthPolicy;
use super::growth_policy::accepted_programs::AcceptedPrograms;
use super::growth_policy::growth_gate::GrowthGate;
use super::measurement::Measurement;
use super::missing_subject::MissingSubject;
use super::results::{ProgramResult, ResultSet};

pub struct InstructionGate<'a> {
    baseline: &'a ResultSet,
    candidate: &'a ResultSet,
    accepted: AcceptedPrograms,
}

impl<'a> InstructionGate<'a> {
    pub fn new(baseline: &'a ResultSet, candidate: &'a ResultSet, accepted: Vec<String>) -> Self {
        Self {
            baseline,
            candidate,
            accepted: AcceptedPrograms::new(Self::POLICY, accepted),
        }
    }

    fn measurements(
        baseline: &'a ProgramResult,
        candidate: &'a ProgramResult,
    ) -> Option<(&'a Measurement, &'a Measurement)> {
        baseline
            .measurement
            .as_ref()
            .zip(candidate.measurement.as_ref())
    }
}

impl<'a> GrowthGate<'a> for InstructionGate<'a> {
    const POLICY: &'static GrowthPolicy = &GrowthPolicy::INSTRUCTIONS;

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
        Self::measurements(baseline, candidate)
            .into_iter()
            .flat_map(|(before, after)| {
                before.rows().map(move |(stage, _)| {
                    GrowthChange::new(&candidate.program, stage, before.change_of(stage, after))
                        .part_of(before.total())
                })
            })
            .collect()
    }

    fn missing_of(
        &self,
        baseline: &'a ProgramResult,
        candidate: &'a ProgramResult,
    ) -> Vec<MissingSubject<'a>> {
        Self::measurements(baseline, candidate)
            .into_iter()
            .flat_map(|(before, after)| {
                before
                    .modules()
                    .filter(|stage| after.instructions_of(stage).is_none())
                    .map(|stage| MissingSubject::new(&candidate.program, stage))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::bench::growth_finding::GrowthFinding;
    use crate::bench::results::Counters;

    struct InstructionGateFixture;

    impl InstructionGateFixture {
        const STAGE: &'static str = "check";
        const OTHER_INSTRUCTIONS: u64 = 10_000;

        fn checked(instructions: u64) -> ResultSet {
            ResultSet::new(vec![Self::program("warehouse", instructions)])
        }

        fn two_checked(warehouse: u64, orders: u64) -> ResultSet {
            ResultSet::new(vec![
                Self::program("warehouse", warehouse),
                Self::program("orders", orders),
            ])
        }

        fn unstaged() -> ResultSet {
            ResultSet::new(vec![Self::unstaged_program("warehouse")])
        }

        fn unstaged_program(program: &str) -> ProgramResult {
            ProgramResult {
                program: program.to_string(),
                measurement: Some(
                    Measurement::new(BTreeMap::new(), Self::OTHER_INSTRUCTIONS).unwrap(),
                ),
                counters: Counters::new(),
            }
        }

        fn program(program: &str, instructions: u64) -> ProgramResult {
            let total = Self::OTHER_INSTRUCTIONS + instructions;
            Self::program_of(program, instructions, total)
        }

        fn rise_in_program_of(total: u64, [before, after]: [u64; 2]) -> Result<String, String> {
            let [baseline, candidate] = [before, after].map(|instructions| {
                ResultSet::new(vec![Self::program_of("warehouse", instructions, total)])
            });
            Self::check(&baseline, &candidate, &[])
        }

        fn program_of(program: &str, instructions: u64, total: u64) -> ProgramResult {
            let stages = BTreeMap::from([(Self::STAGE.to_string(), instructions)]);
            ProgramResult {
                program: program.to_string(),
                measurement: Some(Measurement::new(stages, total).unwrap()),
                counters: Counters::new(),
            }
        }

        fn check(
            baseline: &ResultSet,
            candidate: &ResultSet,
            accepted: &[&str],
        ) -> Result<String, String> {
            let accepted = accepted.iter().map(|program| program.to_string()).collect();
            InstructionGate::new(baseline, candidate, accepted)
                .check()
                .map_err(|failure| failure.to_string())
        }
    }

    #[test]
    fn a_rise_of_exactly_the_tolerance_passes_with_the_pass_line() {
        let checked = InstructionGateFixture::check(
            &InstructionGateFixture::checked(1_000),
            &InstructionGateFixture::checked(1_010),
            &[],
        );
        assert_eq!(
            checked.unwrap(),
            "No stage of any program rose more than 1% and by more than 0.01% of the program's \
             instructions outside the programs that `Instructions-Accepted:` trailers name.\n"
        );
    }

    #[test]
    fn a_rise_just_over_the_tolerance_fails_naming_program_stage_and_percentage() {
        let message = InstructionGateFixture::check(
            &InstructionGateFixture::checked(1_000),
            &InstructionGateFixture::checked(1_011),
            &[],
        )
        .unwrap_err();
        assert!(
            message.contains("\n- `warehouse` `check`: 1,000 to 1,011 (+1.10%)"),
            "{message}"
        );
    }

    #[test]
    fn a_rise_of_a_few_instructions_in_a_tiny_stage_passes() {
        let checked = InstructionGateFixture::rise_in_program_of(200_000_000, [147, 162]);
        assert!(checked.is_ok(), "{checked:?}");
    }

    #[test]
    fn a_tiny_stage_fails_only_past_a_ten_thousandth_of_its_program() {
        let within = InstructionGateFixture::rise_in_program_of(1_000_000, [1_000, 1_100]);
        let past = InstructionGateFixture::rise_in_program_of(1_000_000, [1_000, 1_101]);
        assert!(within.is_ok(), "{within:?}");
        assert!(past.is_err(), "{past:?}");
    }

    #[test]
    fn a_tiny_stage_is_measured_against_the_program_of_the_base() {
        let [baseline, candidate] =
            [(1_000, 1_000_000), (1_101, 2_000_000)].map(|(instructions, total)| {
                ResultSet::new(vec![InstructionGateFixture::program_of(
                    "warehouse",
                    instructions,
                    total,
                )])
            });
        let message = InstructionGateFixture::check(&baseline, &candidate, &[]).unwrap_err();
        assert!(message.contains("- `warehouse` `check`"), "{message}");
    }

    #[test]
    fn a_stage_of_one_percent_of_its_program_fails_past_one_percent() {
        let within = InstructionGateFixture::rise_in_program_of(1_000_000, [10_000, 10_100]);
        let past = InstructionGateFixture::rise_in_program_of(1_000_000, [10_000, 10_101]);
        assert!(within.is_ok(), "{within:?}");
        assert!(past.is_err(), "{past:?}");
    }

    #[test]
    fn the_failure_names_the_trailer_that_accepts_a_rise() {
        let message = InstructionGateFixture::check(
            &InstructionGateFixture::checked(1_000),
            &InstructionGateFixture::checked(1_011),
            &[],
        )
        .unwrap_err();
        assert_eq!(
            message,
            "these stages' instruction counts rose more than 1% and by more than 0.01% of the \
             program's instructions, and no `Instructions-Accepted:` trailer names their \
             program:\n- `warehouse` `check`: 1,000 to 1,011 (+1.10%)"
        );
    }

    #[test]
    fn a_missing_stage_fails_before_any_rise_is_judged() {
        let candidate = ResultSet::new(vec![
            InstructionGateFixture::program("warehouse", 1_011),
            InstructionGateFixture::unstaged_program("orders"),
        ]);
        let message = InstructionGateFixture::check(
            &InstructionGateFixture::two_checked(1_000, 1_000),
            &candidate,
            &[],
        )
        .unwrap_err();
        assert!(
            message.starts_with("the candidate has no `check` for `orders`"),
            "{message}"
        );
    }

    #[test]
    fn an_accepted_program_passes() {
        let checked = InstructionGateFixture::check(
            &InstructionGateFixture::checked(1_000),
            &InstructionGateFixture::checked(2_000),
            &["warehouse"],
        );
        assert!(checked.is_ok());
    }

    #[test]
    fn an_unaccepted_program_beside_an_accepted_one_still_fails() {
        let message = InstructionGateFixture::check(
            &InstructionGateFixture::two_checked(1_000, 1_000),
            &InstructionGateFixture::two_checked(2_000, 1_011),
            &["warehouse"],
        )
        .unwrap_err();
        assert!(message.contains("- `orders` `check`"), "{message}");
        assert!(!message.contains("`warehouse`"), "{message}");
    }

    #[test]
    fn a_fall_passes() {
        let checked = InstructionGateFixture::check(
            &InstructionGateFixture::checked(1_000),
            &InstructionGateFixture::checked(500),
            &[],
        );
        assert!(checked.is_ok());
    }

    #[test]
    fn a_program_missing_from_the_baseline_passes() {
        let checked = InstructionGateFixture::check(
            &ResultSet::new(vec![]),
            &InstructionGateFixture::checked(9_000),
            &[],
        );
        assert!(checked.is_ok());
    }

    #[test]
    fn a_stage_of_the_base_that_the_candidate_lacks_fails() {
        let message = InstructionGateFixture::check(
            &InstructionGateFixture::checked(1_000),
            &InstructionGateFixture::unstaged(),
            &[],
        )
        .unwrap_err();
        assert_eq!(
            message,
            "the candidate has no `check` for `warehouse`, so its growth cannot be checked, \
             and no `Instructions-Accepted:` trailer names the program"
        );
    }

    #[test]
    fn a_stage_the_candidate_lacks_passes_for_an_accepted_program() {
        let checked = InstructionGateFixture::check(
            &InstructionGateFixture::checked(1_000),
            &InstructionGateFixture::unstaged(),
            &["warehouse"],
        );
        assert!(checked.is_ok());
    }

    #[test]
    fn compares_every_stage_the_base_measured_with_other_and_total() {
        let baseline = InstructionGateFixture::checked(1_000);
        let candidate = InstructionGateFixture::checked(1_011);
        let [before, after] = [&baseline, &candidate].map(|results| &results.programs()[0]);
        let changes: Vec<String> = InstructionGate::new(&baseline, &candidate, Vec::new())
            .changes_of(before, after)
            .iter()
            .map(GrowthChange::describe)
            .collect();
        assert_eq!(
            changes,
            [
                "`warehouse` `check`: 1,000 to 1,011 (+1.10%)",
                "`warehouse` `other`: 10,000 to 10,000 (+0.00%)",
                "`warehouse` `total`: 11,000 to 11,011 (+0.10%)",
            ]
        );
    }
}
