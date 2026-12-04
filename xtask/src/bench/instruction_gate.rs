use std::collections::BTreeSet;

use super::change::Change;
use super::gated_instructions::GatedInstructions;
use super::measurement::Measurement;
use super::results::{ProgramResult, ResultSet};
use crate::failure::TaskFailure;

pub struct InstructionGate<'a> {
    baseline: &'a ResultSet,
    candidate: &'a ResultSet,
    accepted: &'a BTreeSet<String>,
}

impl<'a> InstructionGate<'a> {
    pub fn new(
        baseline: &'a ResultSet,
        candidate: &'a ResultSet,
        accepted: &'a BTreeSet<String>,
    ) -> Self {
        Self {
            baseline,
            candidate,
            accepted,
        }
    }

    pub fn check(&self) -> Result<String, TaskFailure> {
        let unaccepted: Vec<String> = self
            .rises()
            .iter()
            .filter(|rise| !self.accepts(rise))
            .map(StageRise::describe)
            .collect();
        match unaccepted.is_empty() {
            true => Ok(format!(
                "No stage of any program rose more than {}% without an `{}` trailer that names its program.\n",
                GatedInstructions::TOLERANCE_PERCENT,
                GatedInstructions::TRAILER
            )),
            false => Err(Self::failure(&unaccepted)),
        }
    }

    fn failure(unaccepted: &[String]) -> TaskFailure {
        let list: String = unaccepted
            .iter()
            .map(|rise| format!("\n- {rise}"))
            .collect();
        TaskFailure::new(format!(
            "these stages' instruction counts rose more than {tolerance}%, and no `{trailer}` trailer names their program:{list}\n\
             A `{trailer} <program>` trailer that the project owner approves lets a program pass.",
            tolerance = GatedInstructions::TOLERANCE_PERCENT,
            trailer = GatedInstructions::TRAILER,
        ))
    }

    fn rises(&self) -> Vec<StageRise<'a>> {
        self.candidate
            .programs()
            .iter()
            .flat_map(|candidate| self.rises_of(candidate))
            .collect()
    }

    fn accepts(&self, rise: &StageRise) -> bool {
        self.accepted.contains(rise.program)
    }

    fn rises_of(&self, candidate: &'a ProgramResult) -> Vec<StageRise<'a>> {
        let baseline = self
            .baseline
            .find(&candidate.program)
            .and_then(|baseline| baseline.measurement.as_ref());
        baseline
            .zip(candidate.measurement.as_ref())
            .into_iter()
            .flat_map(|(before, after)| StageRise::all(&candidate.program, before, after))
            .filter(StageRise::exceeds_tolerance)
            .collect()
    }
}

struct StageRise<'a> {
    program: &'a str,
    stage: &'a str,
    instructions: Change,
}

impl<'a> StageRise<'a> {
    fn all(
        program: &'a str,
        before: &'a Measurement,
        after: &'a Measurement,
    ) -> impl Iterator<Item = Self> {
        before.rows().map(move |(stage, _)| Self {
            program,
            stage,
            instructions: Change::of(before, after, stage),
        })
    }

    fn exceeds_tolerance(&self) -> bool {
        self.instructions
            .rises_more_than_percent(GatedInstructions::TOLERANCE_PERCENT)
    }

    fn describe(&self) -> String {
        let [before, after] = self.instructions.counts();
        format!(
            "`{}` `{}`: {before} to {after} ({})",
            self.program,
            self.stage,
            self.instructions.percent()
        )
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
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
            let accepted = accepted.iter().map(|program| program.to_string()).collect();
            InstructionGate::new(baseline, candidate, &accepted)
                .check()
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
        assert_eq!(
            checked.unwrap(),
            "No stage of any program rose more than 1% without an `Instructions-Accepted:` \
             trailer that names its program.\n"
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
    fn the_failure_names_the_trailer_that_accepts_a_rise() {
        let message = InstructionGateFixture::check(
            &InstructionGateFixture::checked(1_000),
            &InstructionGateFixture::checked(1_011),
            &[],
        )
        .unwrap_err();
        assert!(
            message.contains("`Instructions-Accepted: <program>`"),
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
}
