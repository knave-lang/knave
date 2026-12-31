#[cfg(test)]
mod agent_job_slots;
mod agree;
mod badge;
mod base_revision;
mod bench;
mod cargo;
mod census;
mod changed_functions;
mod changed_lines;
mod checks;
mod complexity;
mod complexity_limit;
mod coverage;
mod crap;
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
mod tasks;
#[cfg(test)]
mod temporary_repository;
mod test_code;
mod test_line_counter;
mod test_lines;
mod test_modules;
mod test_shard;
mod test_shards_task;
mod test_sources;
mod test_timings;
mod verdict;
mod workspace;

use std::path::Path;
use std::process::ExitCode;

use clap::{Parser, Subcommand};

use agree::AgreeTask;
use bench::BenchTask;
use footprint::FootprintTask;
use prepush::PrepushTask;
use release::{NextReleaseTask, ReleaseNotesTask, SetVersionTask, ShipProfilesTask};
use scaling::ScalingTask;
use tasks::coverage_task::CoverageTask;
use tasks::ratchet_task::RatchetTask;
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
        about = "Copy the workspace's profiles into the compiler's manifest, which `cargo install` builds from"
    )]
    ShipProfiles(ShipProfilesTask),
    #[command(
        about = "Print the release notes: the pull requests with a release label first, then the rest"
    )]
    ReleaseNotes(ReleaseNotesTask),
}

impl Task {
    fn run(self) -> ExitCode {
        let manifest_directory = Path::new(env!("CARGO_MANIFEST_DIR"));
        let workspace_root = manifest_directory
            .ancestors()
            .nth(2)
            .unwrap_or(manifest_directory);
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
            Task::Bench(task) => task.run(workspace_root),
            Task::Scaling(scaling) => scaling.run(workspace_root),
            Task::Footprint(footprint) => footprint.run(workspace_root),
            Task::NextRelease(release) => release.run(),
            Task::SetVersion(version) => version.run(workspace_root),
            Task::ShipProfiles(profiles) => profiles.run(workspace_root),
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

    use super::{Task, Tasks};

    #[test]
    fn file_sizes_takes_a_base() {
        let command_line = ["xtask", "file-sizes", "--base", "HEAD^1"];
        let parsed = Tasks::try_parse_from(command_line).expect("the command line parses");
        assert!(matches!(parsed.task, Task::FileSizes(_)));
    }

    #[test]
    fn design_rules_take_a_base() {
        let command_line = ["xtask", "design-rules", "--base", "HEAD^1"];
        let parsed = Tasks::try_parse_from(command_line).expect("the command line parses");
        assert!(matches!(parsed.task, Task::DesignRules(_)));
    }

    #[test]
    fn coverage_takes_a_part() {
        let command_line = ["xtask", "coverage", "emitted-lints"];
        let parsed = Tasks::try_parse_from(command_line).expect("the command line parses");
        assert!(matches!(parsed.task, Task::Coverage(_)));
    }

    #[test]
    fn prepush_takes_a_base() {
        let command_line = ["xtask", "prepush", "--base", "HEAD^1"];
        let parsed = Tasks::try_parse_from(command_line).expect("the command line parses");
        assert!(matches!(parsed.task, Task::Prepush(_)));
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
}
