use std::path::Path;
use std::process::ExitCode;

use clap::{Args, Subcommand};

use crate::base_revision::BaseRevision;
use crate::failure::TaskFailure;
use crate::gate::QualityGate;
use crate::instrumented_tests::CoverageShardsTask;

#[derive(Args)]
#[command(args_conflicts_with_subcommands = true)]
pub struct CoverageTask {
    #[command(flatten)]
    base: BaseRevision,
    #[command(subcommand)]
    part: Option<CoveragePart>,
}

#[derive(Subcommand)]
enum CoveragePart {
    #[command(about = "Run shards of the tests with coverage and write a report for each")]
    Shards(CoverageShardsTask),
    #[command(
        about = "Check the floor, the CRAP limit and the badge against the shards' reports, and refuse a loosened quality limit without its `Limit-Raised:` trailer"
    )]
    Gate(BaseRevision),
    #[command(about = "Check the emitted Rust's lints")]
    EmittedLints,
}

impl CoverageTask {
    pub fn run(self, workspace_root: &Path) -> ExitCode {
        self.attempt(workspace_root)
            .unwrap_or_else(|failure| failure.report())
    }

    fn attempt(self, workspace_root: &Path) -> Result<ExitCode, TaskFailure> {
        let gate = QualityGate::new(workspace_root);
        match self.part {
            None => gate.run(&self.base.fork_point(workspace_root)?),
            Some(CoveragePart::Shards(shards)) => shards.run(workspace_root),
            Some(CoveragePart::Gate(base)) => gate.run_on_shards(&base.fork_point(workspace_root)?),
            Some(CoveragePart::EmittedLints) => gate.run_emitted_lints(),
        }
    }
}

#[cfg(test)]
mod tests {
    use clap::Parser;

    use super::{CoveragePart, CoverageTask};
    use crate::temporary_repository::TemporaryRepository;

    #[derive(Parser)]
    struct CommandLine {
        #[command(flatten)]
        coverage: CoverageTask,
    }

    impl CommandLine {
        fn coverage(arguments: &[&str]) -> CoverageTask {
            let command_line = [&["coverage"], arguments].concat();
            Self::try_parse_from(command_line)
                .expect("the command line parses")
                .coverage
        }

        fn coverage_part(arguments: &[&str]) -> Option<CoveragePart> {
            Self::coverage(arguments).part
        }

        fn failure_without_coverage_directory(name: &str, arguments: &[&str]) -> String {
            let repository = TemporaryRepository::with_package(name);
            repository.write(
                "crates/xtask/src/gate.rs",
                "const MAXIMUM_CRAP: f64 = 8.0;\n",
            );
            repository.write(
                "target/coverage",
                "a file where the coverage directory belongs",
            );
            repository.commit_all();
            match Self::coverage(arguments).attempt(repository.root()) {
                Ok(_) => panic!("the task finished without a coverage directory"),
                Err(failure) => failure.to_string(),
            }
        }
    }

    #[test]
    fn coverage_alone_runs_everything() {
        assert!(CommandLine::coverage_part(&[]).is_none());
    }

    #[test]
    fn coverage_alone_writes_the_single_report_first() {
        let failure =
            CommandLine::failure_without_coverage_directory("coverage-alone", &["--base", "HEAD"]);
        assert!(failure.contains("target/coverage`"), "{failure}");
    }

    #[test]
    fn coverage_gate_reads_the_shard_reports_first() {
        let failure = CommandLine::failure_without_coverage_directory(
            "coverage-gate",
            &["gate", "--base", "HEAD"],
        );
        assert!(failure.contains("shards/"), "{failure}");
    }

    #[test]
    fn coverage_shards_takes_several_shards() {
        assert!(matches!(
            CommandLine::coverage_part(&["shards", "expand", "emit"]),
            Some(CoveragePart::Shards(_))
        ));
    }

    #[test]
    fn coverage_shards_refuses_to_run_no_shard() {
        assert!(CommandLine::try_parse_from(["coverage", "shards"]).is_err());
    }

    #[test]
    fn coverage_gate_judges_the_shards() {
        assert!(matches!(
            CommandLine::coverage_part(&["gate"]),
            Some(CoveragePart::Gate(_))
        ));
    }

    #[test]
    fn coverage_emitted_lints_lints_alone() {
        assert!(matches!(
            CommandLine::coverage_part(&["emitted-lints"]),
            Some(CoveragePart::EmittedLints)
        ));
    }
}
