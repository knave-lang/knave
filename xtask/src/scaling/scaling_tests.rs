use std::path::PathBuf;

use super::program_growth::ProgramGrowth;
use super::program_meter::ProgramMeter;
use super::scaled_program::ScaledProgram;
use super::scaling_results::ScalingResults;
use super::subject_growth::SubjectGrowth;
use super::values_by_size::ValuesBySize;
use crate::bench::{CountedRun, MeasuredCommand, MeasuredRun};
use crate::failure::TaskFailure;

pub struct ScalingTests<Meter> {
    meter: Meter,
    programs: PathBuf,
    extension: String,
}

impl<Meter: ProgramMeter> ScalingTests<Meter> {
    pub fn new(meter: Meter, programs: PathBuf, extension: String) -> Self {
        Self {
            meter,
            programs,
            extension,
        }
    }

    pub fn run(&self) -> Result<ScalingResults, TaskFailure> {
        let quadratic_by_design = self.measure_growths(&[ScaledProgram::QUADRATIC])?;
        let growths = self.measure_growths(&ScaledProgram::ALL)?;
        Ok(ScalingResults::new(growths, quadratic_by_design))
    }

    fn measure_growths(
        &self,
        programs: &[ScaledProgram],
    ) -> Result<Vec<SubjectGrowth>, TaskFailure> {
        let runs = programs
            .iter()
            .flat_map(|program| program.sizes().map(|size| self.write_run(program, size)))
            .collect::<Result<Vec<_>, _>>()?;
        let counted = self.meter.measure(&runs)?;
        let (runs_of_programs, _): (&[ValuesBySize<CountedRun>], _) = counted.as_chunks();
        let growths = programs
            .iter()
            .zip(runs_of_programs)
            .map(|(program, runs)| ProgramGrowth::new(program, runs).subjects())
            .collect::<Result<Vec<_>, _>>()?;
        Ok(growths.into_iter().flatten().collect())
    }

    fn write_run(&self, program: &ScaledProgram, size: usize) -> Result<MeasuredRun, TaskFailure> {
        let entry = program.entry_path(&self.programs, size, &self.extension);
        program.files(size).write_as(&entry)?;
        Ok(MeasuredRun::new(MeasuredCommand::Emit, entry))
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::fs;

    use super::*;
    use crate::bench::{Counters, GatedCounters, Measurement, ProfiledRun, RunOutcome};
    use crate::scaling::verdict::ScalingVerdict;

    struct SourceWordMeter {
        rejected_program: &'static str,
    }

    impl SourceWordMeter {
        const STAGE: &'static str = "expand";

        fn count(&self, run: &MeasuredRun) -> CountedRun {
            let words = Self::word_count(run);
            let stages = BTreeMap::from([(Self::STAGE.to_string(), words)]);
            let profiled = ProfiledRun {
                outcome: self.outcome_of(run),
                measurement: Measurement::new(stages, words).unwrap(),
            };
            let counters = Counters::from([
                (GatedCounters::ALLOCATIONS.to_string(), words),
                (GatedCounters::ALLOCATED_BYTES.to_string(), words),
            ]);
            CountedRun::new(profiled, counters)
        }

        fn word_count(run: &MeasuredRun) -> u64 {
            fs::read_dir(run.directory())
                .unwrap()
                .map(|file| fs::read_to_string(file.unwrap().path()).unwrap())
                .map(|text| text.split_whitespace().count() as u64)
                .sum()
        }

        fn outcome_of(&self, run: &MeasuredRun) -> RunOutcome {
            let name = run.result_name();
            match name.starts_with(self.rejected_program) {
                true => RunOutcome::Rejected,
                false => RunOutcome::Accepted,
            }
        }
    }

    impl ProgramMeter for SourceWordMeter {
        fn measure(&self, runs: &[MeasuredRun]) -> Result<Vec<CountedRun>, TaskFailure> {
            Ok(runs.iter().map(|run| self.count(run)).collect())
        }
    }

    struct ScalingFixture {
        tests: ScalingTests<SourceWordMeter>,
    }

    impl ScalingFixture {
        fn new(name: &str) -> Self {
            Self::rejecting(name, "unbound_names")
        }

        fn rejecting(name: &str, rejected_program: &'static str) -> Self {
            let directory = format!("xtask-scaling-{name}-{}", std::process::id());
            Self {
                tests: ScalingTests::new(
                    SourceWordMeter { rejected_program },
                    std::env::temp_dir().join(directory),
                    "knv".to_string(),
                ),
            }
        }

        fn check(&self, programs: &[ScaledProgram]) -> Result<String, String> {
            let growths = self.tests.measure_growths(programs).unwrap();
            ScalingVerdict::new(&growths, &[])
                .check()
                .map_err(|failure| failure.to_string())
        }
    }

    impl Drop for ScalingFixture {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.tests.programs).ok();
        }
    }

    #[test]
    fn the_scaled_programs_pass_when_the_work_follows_their_size() {
        let checked = ScalingFixture::new("linear").check(&ScaledProgram::ALL);
        assert!(checked.is_ok(), "{checked:?}");
    }

    #[test]
    fn a_known_quadratic_program_fails_on_every_count() {
        let failure = ScalingFixture::new("quadratic")
            .check(&[ScaledProgram::QUADRATIC])
            .unwrap_err();
        for subject in [
            SourceWordMeter::STAGE,
            GatedCounters::ALLOCATIONS,
            GatedCounters::ALLOCATED_BYTES,
        ] {
            let line = format!("- `quadratic_source` `{subject}`: ");
            assert!(failure.contains(&line), "{failure}");
        }
    }

    #[test]
    fn the_whole_run_passes_and_shows_every_program() {
        let fixture = ScalingFixture::new("whole");
        let results = fixture.tests.run().unwrap();
        assert!(results.check(&[]).is_ok());
        let table = results.table();
        for program in ScaledProgram::ALL.iter().chain([&ScaledProgram::QUADRATIC]) {
            assert!(
                table.contains(&format!("| {} | expand |", program.name())),
                "{table}"
            );
        }
    }

    #[test]
    fn refuses_a_program_that_stops_compiling() {
        let fixture = ScalingFixture::rejecting("rejected", "call_chain_500");
        let failure = fixture.tests.run().err().unwrap().to_string();
        assert_eq!(
            failure,
            "`call_chain` of size 500 must compile and is rejected, so its counts say nothing \
             about growth"
        );
    }

    #[test]
    fn refuses_a_program_that_compiles_and_must_not() {
        let fixture = ScalingFixture::rejecting("accepted", "no_program");
        let failure = fixture.tests.run().err().unwrap().to_string();
        assert_eq!(
            failure,
            "`unbound_names` of size 250 must be rejected and compiles, so its counts say \
             nothing about growth"
        );
    }
}
