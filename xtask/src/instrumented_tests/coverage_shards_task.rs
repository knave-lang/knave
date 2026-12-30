use std::path::Path;
use std::process::ExitCode;

use clap::Args;

use super::InstrumentedTests;
use crate::failure::TaskFailure;
use crate::test_shard::TestShard;
use crate::test_timings::TestTimings;

#[derive(Args)]
pub struct CoverageShardsTask {
    #[arg(required = true)]
    shards: Vec<TestShard>,
}

impl CoverageShardsTask {
    pub fn run(&self, root: &Path) -> Result<ExitCode, TaskFailure> {
        let results = InstrumentedTests::new(root).run_shards(&self.shards)?;
        print!("{}", Self::summary(&results));
        Ok(Self::verdict(&results))
    }

    fn summary(results: &[Result<TestTimings, TaskFailure>]) -> String {
        results
            .iter()
            .map(|result| match result {
                Ok(timings) => timings.to_string(),
                Err(failure) => format!("error: {failure}\n"),
            })
            .collect()
    }

    fn verdict(results: &[Result<TestTimings, TaskFailure>]) -> ExitCode {
        if results.iter().all(Result::is_ok) {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use std::process::{ExitCode, ExitStatus, Output};

    use super::CoverageShardsTask;
    use crate::failure::TaskFailure;
    use crate::test_timings::TestTimings;

    struct ShardResult;

    impl ShardResult {
        fn passed() -> Result<TestTimings, TaskFailure> {
            Ok(TestTimings::read(&Output {
                status: ExitStatus::default(),
                stdout: Vec::new(),
                stderr: b"    Finished `test` profile in 2m 47s\n".to_vec(),
            }))
        }

        fn failed() -> Result<TestTimings, TaskFailure> {
            Err(TaskFailure::new("a test failed".to_string()))
        }
    }

    #[test]
    fn the_summary_shows_the_result_of_each_shard_in_order() {
        let results = [ShardResult::failed(), ShardResult::passed()];
        assert_eq!(
            CoverageShardsTask::summary(&results),
            "error: a test failed\nbuilt the tests in 2m 47s\n"
        );
    }

    #[test]
    fn one_failed_shard_fails_the_task() {
        let results = [ShardResult::failed(), ShardResult::passed()];
        assert_eq!(CoverageShardsTask::verdict(&results), ExitCode::FAILURE);
    }

    #[test]
    fn passing_shards_pass_the_task() {
        let results = [ShardResult::passed(), ShardResult::passed()];
        assert_eq!(CoverageShardsTask::verdict(&results), ExitCode::SUCCESS);
    }
}
