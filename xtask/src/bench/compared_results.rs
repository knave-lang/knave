use clap::Args;

use super::comparison::Comparison;
use super::growth_policy::GrowthPolicy;
use super::growth_policy::counter_gate::CounterGate;
use super::growth_policy::instruction_gate::InstructionGate;
use super::report_length::ReportLength;
use super::result_paths::ResultPaths;
use crate::failure::TaskFailure;

#[derive(Args)]
pub struct ComparedResults {
    #[command(flatten)]
    paths: ResultPaths,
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
    pub fn compare(&self, length: ReportLength) -> Result<String, TaskFailure> {
        let [baseline, candidate] = self.paths.load()?;
        let comparison = Comparison::new(
            [&baseline, &candidate],
            self.counters_accepted.clone(),
            self.instructions_accepted.clone(),
        );
        Ok(length.render(&comparison))
    }

    pub fn check_counters(&self) -> Result<String, TaskFailure> {
        let [baseline, candidate] = self.paths.load()?;
        CounterGate::new(&baseline, &candidate, self.counters_accepted.clone()).check()
    }

    pub fn check_instructions(&self) -> Result<String, TaskFailure> {
        let [baseline, candidate] = self.paths.load()?;
        InstructionGate::new(&baseline, &candidate, self.instructions_accepted.clone()).check()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bench::BenchTask;
    use crate::bench::bench_command_fixture::BenchCommandFixture;

    struct ArgumentsFixture;

    impl ArgumentsFixture {
        fn compared(arguments: &[&str]) -> ComparedResults {
            match BenchCommandFixture::parse(arguments) {
                BenchTask::Compare { results, .. }
                | BenchTask::CheckCounters(results)
                | BenchTask::CheckInstructions(results) => results,
                _ => panic!("{arguments:?} parsed to another task"),
            }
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
            ("counters-accepted", "`Counters-Accepted:`", "its rises"),
            (
                "instructions-accepted",
                "`Instructions-Accepted:`",
                "its rises, its missing stages and the whole program when unmeasured",
            ),
        ] {
            let help = BenchCommandFixture::help_of_compare_option(option);
            assert_eq!(
                help,
                format!(
                    "A program that the pull request's {trailer} trailers name, so that the \
                     check accepts {accepted}"
                )
            );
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
