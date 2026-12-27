use crate::bench::{CountedRun, MeasuredRun, MeasuringCompilers};
use crate::failure::TaskFailure;

pub trait ProgramMeter {
    fn measure(&self, runs: &[MeasuredRun]) -> Result<Vec<CountedRun>, TaskFailure>;
}

impl ProgramMeter for MeasuringCompilers {
    fn measure(&self, runs: &[MeasuredRun]) -> Result<Vec<CountedRun>, TaskFailure> {
        self.measure_all(runs)
    }
}
