use super::failure::ScalingFailure;
use super::growth::Growth;
use super::scaled_program::ScaledProgram;
use super::subject_growth::SubjectGrowth;
use super::values_by_size::ValuesBySize;
use crate::bench::{CountedRun, GatedCounters, Measurement};
use crate::failure::TaskFailure;

pub struct ProgramGrowth<'a> {
    program: &'a ScaledProgram,
    runs: &'a ValuesBySize<CountedRun>,
}

impl<'a> ProgramGrowth<'a> {
    const SMALLEST_STAGE_PERCENT: u64 = 1;
    const WHOLE_PERCENT: u64 = 100;
    const COUNTERS: [&'static str; 2] =
        [GatedCounters::ALLOCATIONS, GatedCounters::ALLOCATED_BYTES];

    pub fn new(program: &'a ScaledProgram, runs: &'a ValuesBySize<CountedRun>) -> Self {
        Self { program, runs }
    }

    pub fn subjects(&self) -> Result<Vec<SubjectGrowth>, TaskFailure> {
        self.require_expected_outcomes()?;
        self.stages().map(Ok).chain(self.counters()).collect()
    }

    fn require_expected_outcomes(&self) -> Result<(), TaskFailure> {
        let expected = self.program.outcome();
        self.program
            .sizes()
            .into_iter()
            .zip(self.runs)
            .find(|(_, run)| run.outcome() != expected)
            .map_or(Ok(()), |(size, _)| {
                Err(ScalingFailure::UnexpectedOutcome {
                    program: self.program.name(),
                    size,
                    expected,
                }
                .into())
            })
    }

    fn stages(&self) -> impl Iterator<Item = SubjectGrowth> {
        let [_, _, largest] = self.runs;
        largest
            .measurement()
            .rows()
            .filter(|(stage, _)| *stage != Measurement::TOTAL)
            .filter(|(_, instructions)| self.is_large_enough(*instructions))
            .map(|(stage, _)| {
                let counts = self.runs.each_ref().map(|run| {
                    let instructions = run.measurement().instructions_of(stage);
                    instructions.unwrap_or(0)
                });
                self.growth_of(stage, counts)
            })
    }

    fn is_large_enough(&self, instructions: u64) -> bool {
        let [_, _, largest] = self.runs;
        let smallest = largest.measurement().total() * Self::SMALLEST_STAGE_PERCENT;
        instructions * Self::WHOLE_PERCENT >= smallest
    }

    fn counters(&self) -> impl Iterator<Item = Result<SubjectGrowth, TaskFailure>> {
        Self::COUNTERS.into_iter().map(|counter| {
            let [smallest, middle, largest] = self.runs.each_ref().map(|run| {
                let count = run.counters().get(counter).copied();
                count.ok_or(ScalingFailure::CounterUnreported {
                    counter,
                    program: self.program.name(),
                })
            });
            Ok(self.growth_of(counter, [smallest?, middle?, largest?]))
        })
    }

    fn growth_of(&self, subject: &str, counts: ValuesBySize<u64>) -> SubjectGrowth {
        SubjectGrowth::new(self.program.name(), subject, Growth::new(counts))
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::bench::{Counters, ProfiledRun, RunOutcome};

    struct RunsFixture;

    impl RunsFixture {
        const TOTAL: u64 = 10_000;

        fn subjects(check: ValuesBySize<u64>) -> Vec<String> {
            let runs = check.map(|instructions| Self::run(instructions, Self::counters()));
            ProgramGrowth::new(&ScaledProgram::CALL_CHAIN, &runs)
                .subjects()
                .unwrap()
                .iter()
                .map(ToString::to_string)
                .collect()
        }

        fn run(check: u64, counters: Counters) -> CountedRun {
            let stages = BTreeMap::from([("check".to_string(), check)]);
            let profiled = ProfiledRun {
                outcome: RunOutcome::Accepted,
                measurement: Measurement::new(stages, Self::TOTAL).unwrap(),
            };
            CountedRun::new(profiled, counters)
        }

        fn counters() -> Counters {
            [GatedCounters::ALLOCATIONS, GatedCounters::ALLOCATED_BYTES]
                .map(|counter| (counter.to_string(), 8))
                .into_iter()
                .collect()
        }
    }

    #[test]
    fn covers_the_stages_and_the_two_allocation_counters() {
        assert_eq!(
            RunsFixture::subjects([100, 200, 400]),
            [
                "`call_chain` `check`: 100 to 200 to 400 (exponent 1.00)",
                "`call_chain` `other`: 9,900 to 9,800 to 9,600 (exponent 0.00)",
                "`call_chain` `allocator.allocations`: 8 to 8 to 8 (exponent 0.00)",
                "`call_chain` `allocator.allocated_bytes`: 8 to 8 to 8 (exponent 0.00)",
            ]
        );
    }

    #[test]
    fn a_stage_counts_from_one_percent_of_the_largest_run() {
        let covers_check = |largest: u64| {
            let subjects = RunsFixture::subjects([1, 10, largest]);
            subjects.iter().any(|subject| subject.contains("`check`"))
        };
        assert!(!covers_check(99));
        assert!(covers_check(100));
    }

    #[test]
    fn refuses_runs_that_report_no_allocations() {
        let runs = [1, 2, 3].map(|check| RunsFixture::run(check, Counters::new()));
        let failure = ProgramGrowth::new(&ScaledProgram::CALL_CHAIN, &runs)
            .subjects()
            .unwrap_err()
            .to_string();
        assert!(failure.contains("`allocator.allocations`"), "{failure}");
    }
}
