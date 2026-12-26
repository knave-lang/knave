use super::measured_run::MeasuredRun;
use super::measurement::Measurement;
use super::profiled_run::ProfiledRun;
use super::results::{Counters, ProgramResult};
use super::run_outcome::RunOutcome;

pub struct CountedRun {
    outcome: RunOutcome,
    measurement: Measurement,
    counters: Counters,
}

impl CountedRun {
    pub fn new(profiled: ProfiledRun, counters: Counters) -> Self {
        Self {
            outcome: profiled.outcome,
            measurement: profiled.measurement,
            counters,
        }
    }

    pub fn outcome(&self) -> RunOutcome {
        self.outcome
    }

    pub fn measurement(&self) -> &Measurement {
        &self.measurement
    }

    pub fn counters(&self) -> &Counters {
        &self.counters
    }

    pub fn into_result_of(self, run: &MeasuredRun) -> ProgramResult {
        ProgramResult {
            program: run.result_name(),
            measurement: (self.outcome == RunOutcome::Accepted).then_some(self.measurement),
            counters: self.counters,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::path::PathBuf;

    use super::*;
    use crate::bench::measured_command::MeasuredCommand;

    struct CountedRunFixture;

    impl CountedRunFixture {
        const INSTRUCTIONS: u64 = 100;

        fn result(outcome: RunOutcome) -> ProgramResult {
            let run = MeasuredRun::new(MeasuredCommand::Lint, PathBuf::from("/corpus/orders.knv"));
            let profiled = ProfiledRun {
                outcome,
                measurement: Measurement::new(BTreeMap::new(), Self::INSTRUCTIONS).unwrap(),
            };
            CountedRun::new(profiled, Self::counters()).into_result_of(&run)
        }

        fn counters() -> Counters {
            Counters::from([("allocator.allocations".to_string(), 7)])
        }
    }

    #[test]
    fn an_accepted_run_keeps_its_measurement() {
        let result = CountedRunFixture::result(RunOutcome::Accepted);
        assert_eq!(result.program, "orders:lint");
        assert_eq!(
            result.measurement.as_ref().map(Measurement::total),
            Some(CountedRunFixture::INSTRUCTIONS)
        );
        assert_eq!(result.counters, CountedRunFixture::counters());
    }

    #[test]
    fn a_rejected_run_keeps_only_its_counters() {
        let result = CountedRunFixture::result(RunOutcome::Rejected);
        assert_eq!(result.measurement, None);
        assert_eq!(result.counters, CountedRunFixture::counters());
    }
}
