use super::measurement::Measurement;
use super::run_outcome::RunOutcome;

pub struct ProfiledRun {
    pub outcome: RunOutcome,
    pub measurement: Measurement,
}
