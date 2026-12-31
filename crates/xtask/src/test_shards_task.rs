use std::path::Path;
use std::process::{Command, ExitCode, ExitStatus};

use clap::Args;

use crate::cargo::Cargo;
use crate::failure::TaskFailure;
use crate::test_shard::TestShard;
use crate::workspace::CargoWorkspace;

#[derive(Args)]
pub struct TestShardsTask {
    #[arg(required = true)]
    shards: Vec<TestShard>,
}

impl TestShardsTask {
    const EVERY_PACKAGE: [&'static str; 2] = ["test", "--workspace"];

    pub fn run(&self, root: &Path) -> Result<ExitCode, TaskFailure> {
        let integration_tests = CargoWorkspace::read(root)?.integration_test_names();
        let statuses = self
            .shards
            .iter()
            .map(|shard| Self::run_shard(root, &shard.cargo_arguments(&integration_tests)))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Self::verdict(&statuses))
    }

    fn run_shard(root: &Path, selection: &[String]) -> Result<ExitStatus, TaskFailure> {
        Self::cargo_test(root, selection)
            .status()
            .map_err(|error| TaskFailure::tool_missing("cargo test", error))
    }

    fn cargo_test(root: &Path, selection: &[String]) -> Command {
        let mut command = Cargo::command();
        command
            .current_dir(root)
            .args(Self::EVERY_PACKAGE)
            .args(selection);
        command
    }

    fn verdict(statuses: &[ExitStatus]) -> ExitCode {
        if statuses.iter().all(ExitStatus::success) {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;
    use std::fs;
    use std::os::unix::process::ExitStatusExt;
    use std::path::Path;
    use std::process::{ExitCode, ExitStatus};

    use clap::ValueEnum;
    use yaml_rust2::{Yaml, YamlLoader};

    use super::TestShardsTask;
    use crate::test_shard::TestShard;
    use crate::workspace::WorkspaceFixture;

    struct MacosWorkflow;

    impl MacosWorkflow {
        const PATH: &'static str = ".github/workflows/macos.yml";

        fn shards() -> Vec<String> {
            let job = Self::cargo_job();
            let mut shards: Vec<String> = job["strategy"]["matrix"]["shards"]
                .as_vec()
                .expect("the matrix lists the shards of each job")
                .iter()
                .filter_map(Yaml::as_str)
                .flat_map(str::split_whitespace)
                .map(str::to_string)
                .collect();
            shards.sort();
            shards
        }

        fn commands() -> Vec<String> {
            let steps = Self::cargo_job()["steps"].clone();
            steps
                .into_iter()
                .filter_map(|step| step["run"].as_str().map(str::to_string))
                .collect()
        }

        fn cargo_job() -> Yaml {
            let text = fs::read_to_string(WorkspaceFixture::repository_root().join(Self::PATH))
                .expect("the workflow reads");
            let documents = YamlLoader::load_from_str(&text).expect("the workflow is YAML");
            documents[0]["jobs"]["cargo"].clone()
        }
    }

    #[test]
    fn the_shard_runs_over_every_package_from_the_workspace_root() {
        let selection = ["--test", "stages"].map(String::from);
        let command = TestShardsTask::cargo_test(Path::new("/checkout"), &selection);
        assert_eq!(command.get_current_dir(), Some(Path::new("/checkout")));
        assert_eq!(
            command.get_args().collect::<Vec<_>>(),
            ["test", "--workspace", "--test", "stages"].map(OsStr::new)
        );
    }

    #[test]
    fn one_failed_shard_fails_the_task() {
        const FAILED_TESTS: i32 = 101 << 8;
        let verdict = TestShardsTask::verdict(&[FAILED_TESTS, 0].map(ExitStatus::from_raw));
        assert_eq!(verdict, ExitCode::FAILURE);
    }

    #[test]
    fn passing_shards_pass_the_task() {
        let verdict = TestShardsTask::verdict(&[0, 0].map(ExitStatus::from_raw));
        assert_eq!(verdict, ExitCode::SUCCESS);
    }

    #[test]
    fn the_macos_checks_run_every_shard_once() {
        let mut every_shard: Vec<String> = TestShard::value_variants()
            .iter()
            .filter_map(ValueEnum::to_possible_value)
            .map(|shard| shard.get_name().to_string())
            .collect();
        every_shard.sort();
        assert_eq!(MacosWorkflow::shards(), every_shard);
    }

    #[test]
    fn each_macos_job_runs_the_shards_it_names() {
        assert_eq!(
            MacosWorkflow::commands(),
            ["nix develop .#ci -c cargo xtask test-shards ${{ matrix.shards }}"]
        );
    }
}
