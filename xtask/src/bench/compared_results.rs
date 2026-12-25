use std::path::PathBuf;

use clap::Args;

use super::comparison::Comparison;
use super::growth_policy::GrowthPolicy;
use super::growth_policy::counter_gate::CounterGate;
use super::growth_policy::instruction_gate::InstructionGate;
use super::reference::Reference;
use super::report_length::ReportLength;
use super::results::ResultSet;
use crate::failure::TaskFailure;

#[derive(Args)]
pub struct ComparedResults {
    baseline: PathBuf,
    candidate: PathBuf,
    #[arg(
        long = GrowthPolicy::COUNTERS.option(),
        action = clap::ArgAction::Append,
        help = GrowthPolicy::COUNTERS.option_help()
    )]
    counters_accepted: Vec<String>,
    #[arg(
        long = GrowthPolicy::INSTRUCTIONS.option(),
        action = clap::ArgAction::Append,
        help = GrowthPolicy::INSTRUCTIONS.option_help()
    )]
    instructions_accepted: Vec<String>,
}

impl ComparedResults {
    pub fn compare(
        &self,
        length: ReportLength,
        reference: Reference,
    ) -> Result<String, TaskFailure> {
        let [baseline, candidate] = self.load()?;
        let comparison = Comparison::new(
            [&baseline, &candidate],
            self.counters_accepted.clone(),
            self.instructions_accepted.clone(),
        )
        .against(reference);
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

        fn report_of_uncounted_baseline(options: &[&str]) -> String {
            let directory = concat!(env!("CARGO_MANIFEST_DIR"), "/fixtures/bench");
            let baseline = format!("{directory}/headless-results.tsv");
            let candidate = format!("{directory}/counted-results.tsv");
            let arguments = ["compare", &baseline, &candidate];
            match Self::parse(&[&arguments, options].concat()) {
                BenchTask::Compare {
                    results,
                    length,
                    against,
                } => results.compare(length, against).unwrap(),
                _ => panic!("{options:?} parsed to another task"),
            }
        }

        fn help_of(option: &str) -> String {
            BenchTask::augment_subcommands(Command::new(Self::COMMAND))
                .find_subcommand("compare")
                .unwrap()
                .get_arguments()
                .find(|argument| argument.get_long() == Some(option))
                .and_then(|argument| argument.get_help())
                .unwrap()
                .to_string()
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
    fn the_help_of_each_option_names_its_own_trailer() {
        for (option, trailer, accepted) in [
            ("counters-accepted", "`Counters-Accepted:`", "rises"),
            (
                "instructions-accepted",
                "`Instructions-Accepted:`",
                "rises and missing stages",
            ),
        ] {
            let help = ArgumentsFixture::help_of(option);
            assert_eq!(
                help,
                format!(
                    "A program that the pull request's {trailer} trailers name, so that its \
                     {accepted} pass"
                )
            );
        }
    }

    #[test]
    fn compares_against_the_base_unless_told_otherwise() {
        for options in [&[][..], &["--against=base"]] {
            let report = ArgumentsFixture::report_of_uncounted_baseline(options);
            assert!(report.contains("The base has no counters"), "{report}");
        }
    }

    #[test]
    fn compares_against_the_accepted_baseline_when_told() {
        let options = ["--against=accepted-baseline"];
        let report = ArgumentsFixture::report_of_uncounted_baseline(&options);
        assert!(
            report.contains("The accepted baseline has no counters"),
            "{report}"
        );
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
