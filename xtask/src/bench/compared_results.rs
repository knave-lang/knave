use std::path::PathBuf;

use clap::Args;

use super::comparison::Comparison;
use super::counter_gate::CounterGate;
use super::growth_policy::growth_gate::GrowthGate;
use super::instruction_gate::InstructionGate;
use super::report_length::ReportLength;
use super::results::ResultSet;
use crate::failure::TaskFailure;

#[derive(Args)]
pub struct ComparedResults {
    baseline: PathBuf,
    candidate: PathBuf,
    #[arg(
        long,
        action = clap::ArgAction::Append,
        help = "A program whose counter rise a `Counters-Accepted:` trailer of the pull request accepts"
    )]
    counters_accepted: Vec<String>,
    #[arg(
        long,
        action = clap::ArgAction::Append,
        help = "A program whose instruction rise an `Instructions-Accepted:` trailer of the pull request accepts"
    )]
    instructions_accepted: Vec<String>,
}

impl ComparedResults {
    pub fn compare(&self, length: ReportLength) -> Result<String, TaskFailure> {
        let [baseline, candidate] = self.load()?;
        let comparison = Comparison::new(
            [&baseline, &candidate],
            self.counters_accepted.clone(),
            self.instructions_accepted.clone(),
        );
        Ok(length.render(&comparison))
    }

    pub fn check_counters(&self) -> Result<String, TaskFailure> {
        let [baseline, candidate] = self.load()?;
        CounterGate::new(&baseline, &candidate, self.counters_accepted.clone()).check()
    }

    pub fn check_instructions(&self) -> Result<String, TaskFailure> {
        let [baseline, candidate] = self.load()?;
        InstructionGate::new(&baseline, &candidate, self.instructions_accepted.clone()).check()
    }

    fn load(&self) -> Result<[ResultSet; 2], TaskFailure> {
        Ok([
            ResultSet::load(&self.baseline)?,
            ResultSet::load(&self.candidate)?,
        ])
    }
}

#[cfg(test)]
mod tests {
    use clap::{Command, FromArgMatches, Subcommand};

    use super::*;
    use crate::bench::BenchTask;

    struct ArgumentsFixture;

    impl ArgumentsFixture {
        const COMMAND: &'static str = "bench";

        fn compared(arguments: &[&str]) -> ComparedResults {
            match Self::parse(arguments) {
                BenchTask::Compare { results, .. }
                | BenchTask::CheckCounters(results)
                | BenchTask::CheckInstructions(results) => results,
                _ => panic!("{arguments:?} parsed to another task"),
            }
        }

        fn parse(arguments: &[&str]) -> BenchTask {
            let command = BenchTask::augment_subcommands(Command::new(Self::COMMAND));
            let matches = command
                .try_get_matches_from([Self::COMMAND].iter().chain(arguments))
                .unwrap();
            BenchTask::from_arg_matches(&matches).unwrap()
        }
    }

    #[test]
    fn accepts_no_program_by_default() {
        for task in ["compare", "check-counters", "check-instructions"] {
            let compared = ArgumentsFixture::compared(&[task, "a", "b"]);
            assert!(compared.counters_accepted.is_empty(), "{task}");
            assert!(compared.instructions_accepted.is_empty(), "{task}");
        }
    }

    #[test]
    fn check_counters_collects_each_counters_accepted_program() {
        let compared = ArgumentsFixture::compared(&[
            "check-counters",
            "a",
            "b",
            "--counters-accepted=warehouse",
            "--counters-accepted=orders",
        ]);
        assert_eq!(compared.counters_accepted, ["warehouse", "orders"]);
    }

    #[test]
    fn check_instructions_collects_each_instructions_accepted_program() {
        let compared = ArgumentsFixture::compared(&[
            "check-instructions",
            "a",
            "b",
            "--instructions-accepted=warehouse",
            "--instructions-accepted=orders",
        ]);
        assert_eq!(compared.instructions_accepted, ["warehouse", "orders"]);
    }

    #[test]
    fn compare_keeps_each_trailer_s_programs_apart() {
        let compared = ArgumentsFixture::compared(&[
            "compare",
            "a",
            "b",
            "--counters-accepted=warehouse",
            "--instructions-accepted=orders",
        ]);
        assert_eq!(compared.counters_accepted, ["warehouse"]);
        assert_eq!(compared.instructions_accepted, ["orders"]);
    }

    #[test]
    fn takes_an_accepted_program_that_looks_like_a_flag() {
        let compared = ArgumentsFixture::compared(&[
            "compare",
            "a",
            "b",
            "--counters-accepted=--help",
            "--instructions-accepted=--help",
        ]);
        assert_eq!(compared.counters_accepted, ["--help"]);
        assert_eq!(compared.instructions_accepted, ["--help"]);
    }
}
