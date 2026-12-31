mod coverage_shards_task;
mod shard_result;

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use clap::ValueEnum;

use crate::cargo::Cargo;
use crate::failure::TaskFailure;
use crate::lcov::LcovReport;
use crate::test_shard::TestShard;
use crate::test_timings::TestTimings;
use crate::workspace::CargoWorkspace;

pub use coverage_shards_task::CoverageShardsTask;
use shard_result::ShardResult;

pub struct InstrumentedTests<'a> {
    root: &'a Path,
}

impl<'a> InstrumentedTests<'a> {
    const REPORT: &'static str = "target/coverage/lcov.info";
    const SHARD_REPORTS: &'static str = "target/coverage/shards";
    const UNMEASURED_PACKAGE: &'static str = "xtask";
    const FORGET_PREVIOUS_RUNS: [&'static str; 3] = ["llvm-cov", "clean", "--workspace"];
    const KEEP_BUILD_ARTIFACTS: &'static str = "--no-clean";
    const OPTIMIZATION_VARIABLE: &'static str = "CARGO_PROFILE_DEV_OPT_LEVEL";
    const OPTIMIZATION_LEVEL: &'static str = "1";

    pub fn new(root: &'a Path) -> Self {
        Self { root }
    }

    pub fn run(&self) -> Result<LcovReport, TaskFailure> {
        let report = self.root.join(Self::REPORT);
        Self::create_parent(&report)?;
        self.forget_previous_runs()?;
        self.measure(&report, &[])?;
        self.parsed(&report)
    }

    fn parsed(&self, report: &Path) -> Result<LcovReport, TaskFailure> {
        Ok(LcovReport::parse(&Self::read(report)?, self.root))
    }

    fn run_shards(
        &self,
        shards: &[TestShard],
    ) -> Result<impl Iterator<Item = ShardResult>, TaskFailure> {
        let integration_tests = CargoWorkspace::read(self.root)?.integration_test_names();
        self.forget_previous_runs()?;
        Ok(shards
            .iter()
            .map(move |shard| ShardResult::new(*shard, self.run_shard(*shard, &integration_tests))))
    }

    fn run_shard(
        &self,
        shard: TestShard,
        integration_tests: &BTreeSet<String>,
    ) -> Result<TestTimings, TaskFailure> {
        let selection = shard.cargo_arguments(integration_tests);
        let report = self.shard_report(shard);
        Self::create_parent(&report)?;
        let output = self.save_shard_report(&report, |report| self.measure(report, &selection))?;
        Ok(TestTimings::read(&output))
    }

    pub fn merge_shards(&self) -> Result<LcovReport, TaskFailure> {
        let texts = TestShard::value_variants()
            .iter()
            .map(|shard| Self::read(&self.shard_report(*shard)))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(LcovReport::parse(&texts.concat(), self.root))
    }

    fn shard_report(&self, shard: TestShard) -> PathBuf {
        self.root
            .join(Self::SHARD_REPORTS)
            .join(shard.report_file())
    }

    fn save_shard_report<Measured>(
        &self,
        report: &Path,
        measure: impl FnOnce(&Path) -> Result<Measured, TaskFailure>,
    ) -> Result<Measured, TaskFailure> {
        let measured = measure(report)?;
        self.write_relative_paths(report)?;
        Ok(measured)
    }

    fn write_relative_paths(&self, report: &Path) -> Result<(), TaskFailure> {
        let text = LcovReport::with_relative_paths(&Self::read(report)?, self.root);
        fs::write(report, text).map_err(|error| TaskFailure::unwritable(report, error))
    }

    fn read(report: &Path) -> Result<String, TaskFailure> {
        fs::read_to_string(report).map_err(|error| TaskFailure::unreadable(report, error))
    }

    fn forget_previous_runs(&self) -> Result<Output, TaskFailure> {
        self.cargo(|command| command.args(Self::FORGET_PREVIOUS_RUNS))
    }

    fn measure(&self, report: &Path, selection: &[String]) -> Result<Output, TaskFailure> {
        self.cargo(|command| Self::instrumented_run(command, report, selection))
    }

    fn create_parent(report: &Path) -> Result<(), TaskFailure> {
        let Some(directory) = report.parent() else {
            return Ok(());
        };
        fs::create_dir_all(directory).map_err(|error| TaskFailure::unwritable(directory, error))
    }

    fn instrumented_run<'command>(
        command: &'command mut Command,
        report: &Path,
        selection: &[String],
    ) -> &'command mut Command {
        command
            .args(["llvm-cov", Self::KEEP_BUILD_ARTIFACTS, "--workspace"])
            .args(["--exclude-from-report", Self::UNMEASURED_PACKAGE])
            .args(["--lcov", "--output-path"])
            .arg(report)
            .args(selection)
    }

    fn cargo(
        &self,
        arguments: impl FnOnce(&mut Command) -> &mut Command,
    ) -> Result<Output, TaskFailure> {
        let output = arguments(&mut self.optimized_cargo())
            .output()
            .map_err(|error| TaskFailure::tool_missing("cargo llvm-cov", error))?;
        if output.status.success() {
            Ok(output)
        } else {
            Err(TaskFailure::tests_failed(&output))
        }
    }

    fn optimized_cargo(&self) -> Command {
        let mut command = Cargo::command();
        command
            .current_dir(self.root)
            .env(Self::OPTIMIZATION_VARIABLE, Self::OPTIMIZATION_LEVEL);
        command
    }
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::process::Command;

    use super::InstrumentedTests;
    use crate::failure::TaskFailure;

    struct ShardCheckout {
        root: PathBuf,
    }

    impl ShardCheckout {
        const REGISTRY_FILE: &str = "/home/runner/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/serde-1.0.219/src/lib.rs";

        fn new(name: &str) -> Self {
            let root =
                std::env::temp_dir().join(format!("xtask-shard-{name}-{}", std::process::id()));
            fs::create_dir_all(&root).unwrap();
            Self { root }
        }

        fn report(&self) -> PathBuf {
            self.root.join("shard.info")
        }

        fn measured_text(&self) -> String {
            format!(
                "SF:{}/src/lib.rs\nDA:1,1\nend_of_record\nSF:{}\nDA:1,0\nend_of_record\n",
                self.root.display(),
                Self::REGISTRY_FILE
            )
        }

        fn write_measured_report(&self, report: &Path) -> Result<(), TaskFailure> {
            fs::write(report, self.measured_text()).unwrap();
            Ok(())
        }

        fn saved_text(&self) -> String {
            fs::read_to_string(self.report()).unwrap()
        }

        fn expected_text() -> String {
            format!(
                "SF:src/lib.rs\nDA:1,1\nend_of_record\nSF:{}\nDA:1,0\nend_of_record\n",
                Self::REGISTRY_FILE
            )
        }
    }

    impl Drop for ShardCheckout {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    #[test]
    fn writing_relative_paths_strips_only_the_shard_root() {
        let checkout = ShardCheckout::new("relative");
        checkout.write_measured_report(&checkout.report()).unwrap();
        InstrumentedTests::new(&checkout.root)
            .write_relative_paths(&checkout.report())
            .unwrap();
        assert_eq!(checkout.saved_text(), ShardCheckout::expected_text());
    }

    #[test]
    fn a_saved_shard_report_names_workspace_files_relative_to_the_shard() {
        let checkout = ShardCheckout::new("saved");
        InstrumentedTests::new(&checkout.root)
            .save_shard_report(&checkout.report(), |report| {
                checkout.write_measured_report(report)
            })
            .unwrap();
        assert_eq!(checkout.saved_text(), ShardCheckout::expected_text());
    }

    #[test]
    fn the_instrumented_tests_compile_at_optimization_level_one() {
        let command = InstrumentedTests::new(Path::new("/checkout")).optimized_cargo();
        let level = command
            .get_envs()
            .find(|(variable, _)| *variable == OsStr::new("CARGO_PROFILE_DEV_OPT_LEVEL"))
            .and_then(|(_, level)| level);
        assert_eq!(level, Some(OsStr::new("1")));
    }

    #[test]
    fn an_instrumented_run_ends_with_the_shard_selection() {
        let mut command = Command::new("cargo");
        let selection = ["--test", "stages"].map(String::from);
        InstrumentedTests::instrumented_run(&mut command, Path::new("report.info"), &selection);
        let arguments: Vec<_> = command.get_args().collect();
        assert_eq!(
            arguments[arguments.len() - selection.len()..],
            selection.each_ref().map(OsStr::new)
        );
    }

    #[test]
    fn merging_refuses_a_missing_shard_report() {
        let tests = InstrumentedTests::new(Path::new("/nonexistent/workspace"));
        assert!(tests.merge_shards().is_err());
    }
}
