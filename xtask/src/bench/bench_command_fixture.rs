use clap::{Command, FromArgMatches, Subcommand};

use super::BenchTask;

pub struct BenchCommandFixture;

impl BenchCommandFixture {
    const COMMAND: &'static str = "bench";

    pub fn parse(arguments: &[&str]) -> BenchTask {
        let matches = Self::command()
            .try_get_matches_from([Self::COMMAND].iter().chain(arguments))
            .unwrap();
        BenchTask::from_arg_matches(&matches).unwrap()
    }

    pub fn help_of_compare_option(option: &str) -> String {
        Self::command()
            .find_subcommand("compare")
            .unwrap()
            .get_arguments()
            .find(|argument| argument.get_long() == Some(option))
            .and_then(|argument| argument.get_help())
            .unwrap()
            .to_string()
    }

    fn command() -> Command {
        BenchTask::augment_subcommands(Command::new(Self::COMMAND))
    }
}
