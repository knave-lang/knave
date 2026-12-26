use std::fmt;

use crate::bench::RunOutcome;
use crate::failure::TaskFailure;

pub enum ScalingFailure {
    CounterUnreported {
        counter: &'static str,
        program: &'static str,
    },
    UnexpectedOutcome {
        program: &'static str,
        size: usize,
        expected: RunOutcome,
    },
    QuadraticGrowthMissed {
        program: &'static str,
    },
}

impl fmt::Display for ScalingFailure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::CounterUnreported { counter, program } => write!(
                formatter,
                "the counters build of the compiler reported no `{counter}` for `{program}`"
            ),
            Self::UnexpectedOutcome {
                program,
                size,
                expected,
            } => write!(
                formatter,
                "`{program}` of size {size} {}, so its counts say nothing about growth",
                Self::expectation(*expected)
            ),
            Self::QuadraticGrowthMissed { program } => write!(
                formatter,
                "`{program}` grows quadratically by design, and none of its counts reaches the \
                 limit, so the scaling tests cannot see a slowdown"
            ),
        }
    }
}

impl ScalingFailure {
    fn expectation(expected: RunOutcome) -> &'static str {
        match expected {
            RunOutcome::Accepted => "must compile and is rejected",
            RunOutcome::Rejected | RunOutcome::Crashed => "must be rejected and compiles",
        }
    }
}

impl From<ScalingFailure> for TaskFailure {
    fn from(failure: ScalingFailure) -> Self {
        Self::new(failure.to_string())
    }
}
