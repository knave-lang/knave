use super::accepted_programs::AcceptedPrograms;
use super::growth_change::GrowthChange;
use super::growth_gate::GrowthGate;
use super::growth_policy::GrowthPolicy;
use super::missing_subject::MissingSubject;
use super::results::{ProgramResult, ResultSet};
use crate::failure::TaskFailure;

pub struct InstructionGate<'a> {
    baseline: &'a ResultSet,
    candidate: &'a ResultSet,
}

impl<'a> InstructionGate<'a> {
    pub fn new(baseline: &'a ResultSet, candidate: &'a ResultSet) -> Self {
        Self {
            baseline,
            candidate,
        }
    }

    pub fn check(&self, accepted: &AcceptedPrograms) -> Result<String, TaskFailure> {
        if let Some(missing) = self.missing_stage() {
            return Err(TaskFailure::subject_missing(&missing));
        }
        self.verdict(accepted)
    }

    fn missing_stage(&self) -> Option<MissingSubject<'a>> {
        self.candidate.programs().iter().find_map(|candidate| {
            let before = self
                .baseline
                .find(&candidate.program)?
                .measurement
                .as_ref()?;
            let after = candidate.measurement.as_ref()?;
            before
                .modules()
                .find(|stage| after.instructions_of(stage).is_none())
                .map(|stage| MissingSubject::new(&candidate.program, stage))
        })
    }

    fn changes_of(&self, candidate: &'a ProgramResult) -> Vec<GrowthChange<'a>> {
        let baseline = self
            .baseline
            .find(&candidate.program)
            .and_then(|baseline| baseline.measurement.as_ref());
        baseline
            .zip(candidate.measurement.as_ref())
            .into_iter()
            .flat_map(|(before, after)| {
                before.rows().map(move |(stage, _)| {
                    GrowthChange::new(&candidate.program, stage, before.change_of(stage, after))
                })
            })
            .collect()
    }
}

impl<'a> GrowthGate<'a> for InstructionGate<'a> {
    fn policy(&self) -> &'static GrowthPolicy {
        &GrowthPolicy::INSTRUCTIONS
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
    use std::collections::BTreeMap;

    use super::*;
    use crate::bench::measurement::Measurement;
    use crate::bench::results::Counters;

    struct InstructionGateFixture;

    impl InstructionGateFixture {
        const STAGE: &'static str = "check";
        const OTHER_INSTRUCTIONS: u64 = 1_000_000;

        fn checked(instructions: u64) -> ResultSet {
            ResultSet::new(vec![Self::program("warehouse", instructions)])
        }

        fn two_checked(warehouse: u64, orders: u64) -> ResultSet {
            ResultSet::new(vec![
                Self::program("warehouse", warehouse),
                Self::program("orders", orders),
            ])
        }

        fn program(program: &str, instructions: u64) -> ProgramResult {
            let stages = BTreeMap::from([(Self::STAGE.to_string(), instructions)]);
            let total = Self::OTHER_INSTRUCTIONS + instructions;
            ProgramResult {
                program: program.to_string(),
                measurement: Some(Measurement::new(stages, total)),
                counters: Counters::new(),
            }
        }

        fn check(
            baseline: &ResultSet,
            candidate: &ResultSet,
            accepted: &[&str],
        ) -> Result<String, String> {
            let accepted =
                AcceptedPrograms::new(accepted.iter().map(|program| program.to_string()));
            InstructionGate::new(baseline, candidate)
                .check(&accepted)
                .map_err(|failure| failure.to_string())
        }
    }

    #[test]
    fn a_rise_of_exactly_the_tolerance_passes() {
        let checked = InstructionGateFixture::check(
            &InstructionGateFixture::checked(1_000),
            &InstructionGateFixture::checked(1_010),
            &[],
        );
        assert!(checked.is_ok());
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
    fn the_failure_names_the_trailer_that_accepts_a_rise() {
        let message = InstructionGateFixture::check(
            &InstructionGateFixture::checked(1_000),
            &InstructionGateFixture::checked(1_011),
            &[],
        )
        .unwrap_err();
        assert!(
            message.contains("no `Instructions-Accepted:` trailer names their program"),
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
        let candidate = ResultSet::new(vec![ProgramResult {
            program: "warehouse".to_string(),
            measurement: Some(Measurement::new(BTreeMap::new(), 1_000_000)),
            counters: Counters::new(),
        }]);
        let message = InstructionGateFixture::check(
            &InstructionGateFixture::checked(1_000),
            &candidate,
            &["warehouse"],
        )
        .unwrap_err();
        assert_eq!(
            message,
            "the candidate has no `check` for `warehouse`, so its growth cannot be checked"
        );
    }

    #[test]
    fn compares_every_stage_the_base_measured_with_other_and_total() {
        let baseline = InstructionGateFixture::checked(1_000);
        let candidate = InstructionGateFixture::checked(1_011);
        let changes: Vec<String> = InstructionGate::new(&baseline, &candidate)
            .changes()
            .iter()
            .map(GrowthChange::describe)
            .collect();
        assert_eq!(
            changes,
            [
                "`warehouse` `check`: 1,000 to 1,011 (+1.10%)",
                "`warehouse` `other`: 1,000,000 to 1,000,000 (+0.00%)",
                "`warehouse` `total`: 1,001,000 to 1,001,011 (+0.00%)",
            ]
        );
    }
}
