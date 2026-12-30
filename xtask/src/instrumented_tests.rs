mod coverage_shards_task;

use std::collections::BTreeSet;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use clap::ValueEnum;
use knave_agree::LeftOutFixtures;

use crate::cargo::Cargo;
use crate::failure::TaskFailure;
use crate::lcov::LcovReport;
use crate::test_selection::TestRun;
use crate::test_shard::TestShard;
use crate::test_timings::TestTimings;
use crate::workspace::CargoWorkspace;

pub use coverage_shards_task::CoverageShardsTask;

pub struct InstrumentedTests<'a> {
    root: &'a Path,
}

impl<'a> InstrumentedTests<'a> {
    const REPORT: &'static str = "target/coverage/lcov.info";
    const SHARD_REPORTS: &'static str = "target/coverage/shards";
    const UNMEASURED_PACKAGE: &'static str = "xtask";
    const FORGET_PREVIOUS_RUNS: [&'static str; 3] = ["llvm-cov", "clean", "--workspace"];
    const KEEP_BUILD_ARTIFACTS: &'static str = "--no-clean";
    const SELECTED_REPORT: &'static str = "target/coverage/selected.info";
    const RUN_WITHOUT_REPORT: [&'static str; 3] = ["llvm-cov", "test", "--no-report"];
    const WRITE_REPORT: [&'static str; 3] = ["llvm-cov", "report", "--lcov"];
    const PACKAGE: &'static str = "--package";
    const OUTPUT_PATH: &'static str = "--output-path";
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

    pub fn run_selected(&self, runs: &[TestRun]) -> Result<LcovReport, TaskFailure> {
        if runs.is_empty() {
            return Ok(LcovReport::parse("", self.root));
        }
        let report = self.root.join(Self::SELECTED_REPORT);
        Self::create_parent(&report)?;
        let packages = CargoWorkspace::read(self.root)?.package_names();
        for arguments in Self::selected_commands(runs, &packages, &report) {
            self.cargo(|command| {
                LeftOutFixtures::leave_out_slow_fixtures(command.args(&arguments))
            })?;
        }
        self.parsed(&report)
    }

    fn selected_commands(
        runs: &[TestRun],
        packages: &BTreeSet<String>,
        report: &Path,
    ) -> Vec<Vec<OsString>> {
        let forget = Self::os_strings(&Self::FORGET_PREVIOUS_RUNS);
        let tests = runs.iter().map(|run| {
            let mut arguments = Self::os_strings(&Self::RUN_WITHOUT_REPORT);
            arguments.extend(run.arguments().iter().map(OsString::from));
            arguments
        });
        let mut write = Self::os_strings(&Self::WRITE_REPORT);
        for package in packages {
            write.extend([OsString::from(Self::PACKAGE), OsString::from(package)]);
        }
        write.extend([
            OsString::from(Self::OUTPUT_PATH),
            report.as_os_str().to_owned(),
        ]);
        std::iter::once(forget)
            .chain(tests)
            .chain([write])
            .collect()
    }

    fn os_strings(arguments: &[&str]) -> Vec<OsString> {
        arguments.iter().map(OsString::from).collect()
    }

    fn parsed(&self, report: &Path) -> Result<LcovReport, TaskFailure> {
        Ok(LcovReport::parse(&Self::read(report)?, self.root))
    }

    pub fn run_shards(
        &self,
        shards: &[TestShard],
    ) -> Result<Vec<Result<TestTimings, TaskFailure>>, TaskFailure> {
        let integration_tests = CargoWorkspace::read(self.root)?.integration_test_names();
        self.forget_previous_runs()?;
        Ok(Self::run_each(shards, |shard| {
            self.run_shard(shard, &integration_tests)
        }))
    }

    fn run_each<Measured>(
        shards: &[TestShard],
        run: impl FnMut(TestShard) -> Result<Measured, TaskFailure>,
    ) -> Vec<Result<Measured, TaskFailure>> {
        shards.iter().copied().map(run).collect()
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
    use std::collections::BTreeSet;
    use std::ffi::OsStr;
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::process::Command;

    use super::InstrumentedTests;
    use crate::failure::TaskFailure;
    use crate::test_selection::TestRun;
    use crate::test_shard::TestShard;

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
    fn a_selected_run_forgets_earlier_builds_runs_each_test_and_reports_each_package() {
        let runs = [
            TestRun::parse("--lib emit::"),
            TestRun::parse("--test stages emit_fixtures"),
        ];
        let packages = BTreeSet::from(["knave".to_string(), "knave-expand".to_string()]);
        let commands: Vec<String> =
            InstrumentedTests::selected_commands(&runs, &packages, Path::new("selected.info"))
                .iter()
                .map(|arguments| {
                    arguments
                        .join(OsStr::new(" "))
                        .to_string_lossy()
                        .into_owned()
                })
                .collect();
        assert_eq!(
            commands,
            [
                "llvm-cov clean --workspace",
                "llvm-cov test --no-report --lib emit::",
                "llvm-cov test --no-report --test stages emit_fixtures",
                "llvm-cov report --lcov --package knave --package knave-expand --output-path selected.info"
            ]
        );
    }

    #[test]
    fn no_selected_runs_measure_nothing_and_run_no_cargo() {
        let tests = InstrumentedTests::new(Path::new("/nonexistent/workspace"));
        let report = tests.run_selected(&[]).expect("nothing runs");
        assert_eq!(report.total().percent(), 0.0);
    }

    #[test]
    fn a_failed_shard_stops_no_later_shard() {
        let results =
            InstrumentedTests::run_each(
                &[TestShard::Expand, TestShard::Emit],
                |shard| match shard {
                    TestShard::Expand => Err(TaskFailure::new("a test failed".to_string())),
                    later => Ok(later.report_file()),
                },
            );
        let reports: Vec<_> = results.into_iter().map(Result::ok).collect();
        assert_eq!(reports, [None, Some("emit.info".to_string())]);
    }

    #[test]
    fn merging_refuses_a_missing_shard_report() {
        let tests = InstrumentedTests::new(Path::new("/nonexistent/workspace"));
        assert!(tests.merge_shards().is_err());
    }
}
