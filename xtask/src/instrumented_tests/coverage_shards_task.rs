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
        results.iter().for_each(Self::print);
        Ok(Self::verdict(&results))
    }

    fn print(result: &Result<TestTimings, TaskFailure>) {
        match result {
            Ok(timings) => print!("{timings}"),
            Err(failure) => eprintln!("error: {failure}"),
        }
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
                stderr: Vec::new(),
            }))
        }

        fn failed() -> Result<TestTimings, TaskFailure> {
            Err(TaskFailure::new("a test failed".to_string()))
        }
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
