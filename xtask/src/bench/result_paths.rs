use std::path::PathBuf;

use clap::Args;

use super::comparison::Comparison;
use super::report_length::ReportLength;
use super::results::ResultSet;
use crate::failure::TaskFailure;

#[derive(Args)]
pub struct ResultPaths {
    baseline: PathBuf,
    candidate: PathBuf,
}

impl ResultPaths {
    pub fn compare_with_accepted(&self, length: ReportLength) -> Result<String, TaskFailure> {
        let [accepted, candidate] = self.load()?;
        Ok(length.render(&Comparison::with_accepted_baseline([&accepted, &candidate])))
    }

    pub fn load(&self) -> Result<[ResultSet; 2], TaskFailure> {
        Ok([
            ResultSet::load(&self.baseline)?,
            ResultSet::load(&self.candidate)?,
        ])
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use clap::{Command, FromArgMatches, Subcommand};

    use super::*;
    use crate::bench::BenchTask;
    use crate::bench::results::{Counters, ProgramResult};

    struct SavedResultsFixture {
        directory: PathBuf,
    }

    impl SavedResultsFixture {
        const COMMAND: &'static str = "bench";
        const COUNTER: &'static str = "allocator.allocations";

        fn new(name: &str) -> Self {
            let directory =
                std::env::temp_dir().join(format!("xtask-paths-{name}-{}", std::process::id()));
            fs::create_dir_all(&directory).unwrap();
            Self { directory }
        }

        fn brief_report(&self, before: u64, after: u64) -> String {
            let accepted = self.save("accepted.tsv", before);
            let candidate = self.save("candidate.tsv", after);
            let arguments = [
                Self::COMMAND,
                "compare-accepted",
                "--length=brief",
                accepted.to_str().unwrap(),
                candidate.to_str().unwrap(),
            ];
            Self::parse(&arguments).report(&self.directory).unwrap()
        }

        fn parse(arguments: &[&str]) -> BenchTask {
            let command = BenchTask::augment_subcommands(Command::new(Self::COMMAND));
            let matches = command.try_get_matches_from(arguments).unwrap();
            BenchTask::from_arg_matches(&matches).unwrap()
        }

        fn save(&self, file: &str, allocations: u64) -> PathBuf {
            let path = self.directory.join(file);
            let inventory = ProgramResult {
                program: "inventory".to_string(),
                measurement: None,
                counters: Counters::from([(Self::COUNTER.to_string(), allocations)]),
            };
            ResultSet::new(vec![inventory]).save(&path).unwrap();
            path
        }
    }

    impl Drop for SavedResultsFixture {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.directory).unwrap();
        }
    }

    #[test]
    fn compares_the_saved_candidate_with_the_saved_accepted_baseline() {
        let fixture = SavedResultsFixture::new("accepted");
        let report = fixture.brief_report(1_000, 1_100);
        assert!(
            report.contains("- `inventory` `allocator.allocations`: 1,000 to 1,100 (+10.00%)\n"),
            "{report}"
        );
        assert!(!report.contains("Every stage of every program"), "{report}");
    }
}
