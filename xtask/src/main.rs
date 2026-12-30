#[cfg(test)]
mod agent_job_slots;
mod agree;
mod badge;
mod base_revision;
mod bench;
mod cargo;
mod census;
mod changed_function;
mod changed_functions;
mod changed_lines;
mod checks;
mod complexity;
mod complexity_limit;
mod coverage;
mod crap;
mod crap_forecast;
mod crap_forecast_task;
mod design;
mod emitted_lints;
mod failure;
mod footprint;
mod fork_point;
mod function_owner;
mod functions;
mod gate;
mod git;
mod instrumented_tests;
mod language;
mod language_rules;
mod lcov;
mod limit_approvals;
mod limit_constants;
mod limit_guard;
mod loosened_limit;
mod outlook;
mod parsed_source;
mod prepush;
mod production_lines;
mod production_sources;
mod ratchet;
mod ratchet_gate;
mod reduction_arguments;
mod release;
mod renames;
mod repeated_limit;
mod revision_tree;
mod rise_approvals;
mod rules_file;
mod scaling;
mod source_file;
mod source_format;
mod source_format_paths;
#[cfg(test)]
mod temporary_repository;
mod test_code;
mod test_line_counter;
mod test_lines;
mod test_modules;
mod test_selection;
mod test_shard;
mod test_shards_task;
mod test_sources;
mod test_timings;
mod verdict;
mod workspace;

use std::path::Path;
use std::process::ExitCode;

use clap::{Args, Parser, Subcommand};

use agree::AgreeTask;
use base_revision::BaseRevision;
use bench::BenchTask;
use crap_forecast_task::CrapForecastTask;
use design::DesignRules;
use failure::TaskFailure;
use footprint::FootprintTask;
use gate::QualityGate;
use instrumented_tests::InstrumentedTests;
use language_rules::LanguageRulesCensus;
use prepush::PrepushTask;
use production_lines::ProductionLineCensus;
use ratchet_gate::RatchetGate;
use release::{NextReleaseTask, ReleaseNotesTask, SetVersionTask};
use scaling::ScalingTask;
use test_lines::TestLineCensus;
use test_shard::TestShard;
use test_shards_task::TestShardsTask;

#[derive(Parser)]
#[command(about = "Development tasks for this repository")]
struct Tasks {
    #[command(subcommand)]
    task: Task,
}

#[derive(Subcommand)]
enum Task {
    #[command(
        about = "Generate programs from seeds and report where check, rustc and the compiled program disagree"
    )]
    Agree(AgreeTask),
    #[command(
        about = "Run the tests with coverage, then check the coverage floor, the CRAP limit, the README badge and the emitted Rust's lints, and refuse a loosened quality limit without its `Limit-Raised:` trailer"
    )]
    Coverage(CoverageTask),
    #[command(
        about = "Run shards of the tests without coverage. The `macOS checks` workflow runs it"
    )]
    TestShards(TestShardsTask),
    #[command(
        about = "Check that no Rust file over the production line limit or the test line limit and no file of the language rules over a word or line limit is new or grew since the base, unless a `Rise-Accepted:` trailer names its limit and subject, and that no quality limit is loosened without a `Limit-Raised:` trailer"
    )]
    FileSizes(RatchetTask),
    #[command(
        about = "Check that no type, function, module or folder over a design rule's limit is new or grew since the base, unless a `Rise-Accepted:` trailer names its limit and subject, and that no quality limit is loosened without a `Limit-Raised:` trailer"
    )]
    DesignRules(RatchetTask),
    #[command(
        about = "Before a push, run CI's cheap gates where they judge the changes since the branch forked: the layout of every checked source, file sizes, design rules, quality limits and the complexity of each changed function"
    )]
    Prepush(PrepushTask),
    #[command(
        about = "Run the tests that reach the functions changed since the branch forked under coverage, and forecast CI's CRAP gate on them. The `CRAP forecast` workflow runs it"
    )]
    CrapForecast(CrapForecastTask),
    #[command(
        subcommand,
        about = "Measure the compiler's front end under callgrind, or compare two measurements"
    )]
    Bench(BenchTask),
    #[command(
        about = "Fail when a stage of the compiler, or its allocations, grows faster than linear on programs generated at three sizes. Uses the compilers that the last `bench measure` built"
    )]
    Scaling(ScalingTask),
    #[command(
        about = "Measure the CPU, the memory and the disk that sessions of the last compiler that `bench measure` built take, against the targets of RFC 0063"
    )]
    Footprint(FootprintTask),
    #[command(
        about = "Print the tag that follows the latest release, bumped by the pull requests' labels"
    )]
    NextRelease(NextReleaseTask),
    #[command(about = "Write a version into the crate's manifest and its lock file entry")]
    SetVersion(SetVersionTask),
    #[command(
        about = "Print the release notes: the pull requests with a release label first, then the rest"
    )]
    ReleaseNotes(ReleaseNotesTask),
}

#[derive(Args)]
struct RatchetTask {
    #[command(flatten)]
    base: BaseRevision,
}

#[derive(Args)]
#[command(args_conflicts_with_subcommands = true)]
struct CoverageTask {
    #[command(flatten)]
    base: BaseRevision,
    #[command(subcommand)]
    part: Option<CoveragePart>,
}

#[derive(Subcommand)]
enum CoveragePart {
    #[command(about = "Run one shard of the tests with coverage and write its report")]
    Shard { shard: TestShard },
    #[command(
        about = "Check the floor, the CRAP limit and the badge against the shards' reports, and refuse a loosened quality limit without its `Limit-Raised:` trailer"
    )]
    Gate(BaseRevision),
    #[command(about = "Check the emitted Rust's lints")]
    EmittedLints,
}

impl RatchetTask {
    fn check_file_sizes(&self, workspace_root: &Path) -> Result<ExitCode, TaskFailure> {
        self.gate(workspace_root)?.run(&[
            &ProductionLineCensus,
            &TestLineCensus,
            &LanguageRulesCensus,
        ])
    }

    fn check_design_rules(&self, workspace_root: &Path) -> Result<ExitCode, TaskFailure> {
        self.gate(workspace_root)?.run(&[&DesignRules])
    }

    fn gate(&self, workspace_root: &Path) -> Result<RatchetGate, TaskFailure> {
        let fork_point = self.base.fork_point(workspace_root)?;
        Ok(RatchetGate::new(workspace_root, fork_point))
    }
}

impl CoverageTask {
    fn run(self, workspace_root: &Path) -> ExitCode {
        self.attempt(workspace_root)
            .unwrap_or_else(|failure| failure.report())
    }

    fn attempt(self, workspace_root: &Path) -> Result<ExitCode, TaskFailure> {
        let gate = QualityGate::new(workspace_root);
        match self.part {
            None => gate.run(&self.base.fork_point(workspace_root)?),
            Some(CoveragePart::Shard { shard }) => Self::run_shard(workspace_root, shard),
            Some(CoveragePart::Gate(base)) => gate.run_on_shards(&base.fork_point(workspace_root)?),
            Some(CoveragePart::EmittedLints) => gate.run_emitted_lints(),
        }
    }

    fn run_shard(workspace_root: &Path, shard: TestShard) -> Result<ExitCode, TaskFailure> {
        let timings = InstrumentedTests::new(workspace_root).run_shard(shard)?;
        print!("{timings}");
        Ok(ExitCode::SUCCESS)
    }
}

impl Task {
    fn run(self) -> ExitCode {
        let manifest_directory = Path::new(env!("CARGO_MANIFEST_DIR"));
        let workspace_root = manifest_directory.parent().unwrap_or(manifest_directory);
        match self {
            Task::Agree(agree) => agree.run(workspace_root),
            Task::Coverage(coverage) => coverage.run(workspace_root),
            Task::TestShards(shards) => shards
                .run(workspace_root)
                .unwrap_or_else(|failure| failure.report()),
            Task::FileSizes(sizes) => sizes
                .check_file_sizes(workspace_root)
                .unwrap_or_else(|failure| failure.report()),
            Task::DesignRules(rules) => rules
                .check_design_rules(workspace_root)
                .unwrap_or_else(|failure| failure.report()),
            Task::Prepush(prepush) => prepush.run(workspace_root),
            Task::CrapForecast(forecast) => forecast.run(workspace_root),
            Task::Bench(task) => task.run(workspace_root),
            Task::Scaling(scaling) => scaling.run(workspace_root),
            Task::Footprint(footprint) => footprint.run(workspace_root),
            Task::NextRelease(release) => release.run(),
            Task::SetVersion(version) => version.run(workspace_root),
            Task::ReleaseNotes(notes) => notes.run(),
        }
    }
}

fn main() -> ExitCode {
    Tasks::parse().task.run()
}

#[cfg(test)]
mod tests {
    use clap::Parser;

    use super::{BaseRevision, CoveragePart, CoverageTask, Task, Tasks};
    use crate::temporary_repository::TemporaryRepository;
    use crate::test_shard::TestShard;

    struct CommandLine;

    impl CommandLine {
        fn coverage(arguments: &[&str]) -> CoverageTask {
            let command_line = [&["xtask", "coverage"], arguments].concat();
            match Tasks::try_parse_from(command_line)
                .expect("the command line parses")
                .task
            {
                Task::Coverage(coverage) => coverage,
                _ => panic!("the command line names another task"),
            }
        }

        fn coverage_part(arguments: &[&str]) -> Option<CoveragePart> {
            Self::coverage(arguments).part
        }

        fn failure_without_coverage_directory(name: &str, arguments: &[&str]) -> String {
            let repository = TemporaryRepository::initialized(name);
            repository.write("xtask/src/gate.rs", "const MAXIMUM_CRAP: f64 = 8.0;\n");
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
    fn file_sizes_takes_a_base_that_defaults_to_origin_main() {
        let base = |arguments: &[&str]| match Tasks::try_parse_from(arguments)
            .expect("the command line parses")
            .task
        {
            Task::FileSizes(sizes) => sizes.base,
            _ => panic!("the command line names another task"),
        };
        assert_eq!(
            base(&["xtask", "file-sizes"]),
            BaseRevision::named("origin/main")
        );
        assert_eq!(
            base(&["xtask", "file-sizes", "--base", "HEAD^1"]),
            BaseRevision::named("HEAD^1")
        );
    }

    #[test]
    fn design_rules_take_a_base_that_defaults_to_origin_main() {
        let base = |arguments: &[&str]| match Tasks::try_parse_from(arguments)
            .expect("the command line parses")
            .task
        {
            Task::DesignRules(rules) => rules.base,
            _ => panic!("the command line names another task"),
        };
        assert_eq!(
            base(&["xtask", "design-rules"]),
            BaseRevision::named("origin/main")
        );
        assert_eq!(
            base(&["xtask", "design-rules", "--base", "HEAD^1"]),
            BaseRevision::named("HEAD^1")
        );
    }

    #[test]
    fn prepush_takes_a_base() {
        let command_line = ["xtask", "prepush", "--base", "HEAD^1"];
        let parsed = Tasks::try_parse_from(command_line).expect("the command line parses");
        assert!(matches!(parsed.task, Task::Prepush(_)));
    }

    #[test]
    fn crap_forecast_takes_a_base_and_repeated_extra_runs() {
        let command_line = [
            "xtask",
            "crap-forecast",
            "--base",
            "HEAD^1",
            "--also",
            "--test cli fmt",
            "--also",
            "--lib",
        ];
        let parsed = Tasks::try_parse_from(command_line).expect("the command line parses");
        assert!(matches!(parsed.task, Task::CrapForecast(_)));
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
    fn coverage_shard_names_its_shard() {
        assert!(matches!(
            CommandLine::coverage_part(&["shard", "rest"]),
            Some(CoveragePart::Shard {
                shard: TestShard::Rest
            })
        ));
    }

    #[test]
    fn test_shards_takes_several_shards() {
        let parsed = Tasks::try_parse_from(["xtask", "test-shards", "check", "emit"])
            .expect("the command line parses");
        assert!(matches!(parsed.task, Task::TestShards(_)));
    }

    #[test]
    fn test_shards_refuses_to_run_no_shard() {
        assert!(Tasks::try_parse_from(["xtask", "test-shards"]).is_err());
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
