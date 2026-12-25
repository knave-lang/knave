use clap::{Command, FromArgMatches, Subcommand};

use super::BenchTask;

pub struct BenchCommandFixture;

impl BenchCommandFixture {
    const COMMAND: &'static str = "bench";

    pub fn parse(arguments: &[&str]) -> BenchTask {
        let command = BenchTask::augment_subcommands(Command::new(Self::COMMAND));
        let matches = command
            .try_get_matches_from([Self::COMMAND].iter().chain(arguments))
            .unwrap();
        BenchTask::from_arg_matches(&matches).unwrap()
    }
}
