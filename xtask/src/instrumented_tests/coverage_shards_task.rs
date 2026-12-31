use std::path::Path;
use std::process::ExitCode;

use clap::Args;

use super::InstrumentedTests;
use super::shard_result::ShardResult;
use crate::failure::TaskFailure;
use crate::test_shard::TestShard;

#[derive(Args)]
pub struct CoverageShardsTask {
    #[arg(required = true)]
    shards: Vec<TestShard>,
}

impl CoverageShardsTask {
    pub fn run(&self, root: &Path) -> Result<ExitCode, TaskFailure> {
        let tests = InstrumentedTests::new(root);
        let results = tests.run_shards(&self.shards)?;
        Ok(Self::verdict_after_every_shard(
            results.inspect(|result| print!("{result}")),
        ))
    }

    fn verdict_after_every_shard(results: impl Iterator<Item = ShardResult>) -> ExitCode {
        match results.filter(ShardResult::failed).count() {
            0 => ExitCode::SUCCESS,
            _ => ExitCode::FAILURE,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::process::{ExitCode, ExitStatus, Output};

    use super::{CoverageShardsTask, ShardResult};
    use crate::failure::TaskFailure;
    use crate::test_shard::TestShard;
    use crate::test_timings::TestTimings;

    struct FinishedShard;

    impl FinishedShard {
        fn passed() -> ShardResult {
            let output = Output {
                status: ExitStatus::default(),
                stdout: Vec::new(),
                stderr: Vec::new(),
            };
            ShardResult::new(TestShard::Emit, Ok(TestTimings::read(&output)))
        }

        fn failed() -> ShardResult {
            let failure = TaskFailure::new("a test failed".to_string());
            ShardResult::new(TestShard::Expand, Err(failure))
        }
    }

    #[test]
    fn a_failed_shard_fails_the_task_after_the_later_shards_ran() {
        let mut later_shard_ran = false;
        let later_shard = std::iter::once_with(|| {
            later_shard_ran = true;
            FinishedShard::passed()
        });
        let results = std::iter::once(FinishedShard::failed()).chain(later_shard);
        let verdict = CoverageShardsTask::verdict_after_every_shard(results);
        assert_eq!(verdict, ExitCode::FAILURE);
        assert!(later_shard_ran);
    }

    #[test]
    fn passing_shards_pass_the_task() {
        let results = [FinishedShard::passed(), FinishedShard::passed()];
        let verdict = CoverageShardsTask::verdict_after_every_shard(results.into_iter());
        assert_eq!(verdict, ExitCode::SUCCESS);
    }
}
