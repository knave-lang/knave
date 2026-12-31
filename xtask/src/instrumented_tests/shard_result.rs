use std::fmt;

use crate::failure::TaskFailure;
use crate::test_shard::TestShard;
use crate::test_timings::TestTimings;

pub struct ShardResult {
    shard: TestShard,
    timings: Result<TestTimings, TaskFailure>,
}

impl ShardResult {
    pub fn new(shard: TestShard, timings: Result<TestTimings, TaskFailure>) -> Self {
        Self { shard, timings }
    }

    pub fn failed(&self) -> bool {
        self.timings.is_err()
    }
}

impl fmt::Display for ShardResult {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let shard = self.shard.name();
        match &self.timings {
            Ok(timings) => write!(formatter, "the {shard} shard passed\n{timings}"),
            Err(failure) => writeln!(formatter, "error: the {shard} shard failed: {failure}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::process::{ExitStatus, Output};

    use super::ShardResult;
    use crate::failure::TaskFailure;
    use crate::test_shard::TestShard;
    use crate::test_timings::TestTimings;

    #[test]
    fn a_passed_shard_shows_its_name_and_its_timings() {
        let timings = TestTimings::read(&Output {
            status: ExitStatus::default(),
            stdout: Vec::new(),
            stderr: b"    Finished `test` profile in 2m 47s\n".to_vec(),
        });
        assert_eq!(
            ShardResult::new(TestShard::Emit, Ok(timings)).to_string(),
            "the emit shard passed\nbuilt the tests in 2m 47s\n"
        );
    }

    #[test]
    fn a_failed_shard_shows_its_name_and_its_failure() {
        let failure = TaskFailure::new("a test failed".to_string());
        assert_eq!(
            ShardResult::new(TestShard::Emit, Err(failure)).to_string(),
            "error: the emit shard failed: a test failed\n"
        );
    }
}
