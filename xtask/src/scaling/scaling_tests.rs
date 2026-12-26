use std::path::PathBuf;

use super::failure::ScalingFailure;
use super::known_slowdown::KnownSlowdown;
use super::program_growth::ProgramGrowth;
use super::program_meter::ProgramMeter;
use super::scaled_program::ScaledProgram;
use super::subject_growth::SubjectGrowth;
use super::values_by_size::ValuesBySize;
use super::verdict::ScalingVerdict;
use crate::bench::{CountedRun, MarkdownTable, MeasuredCommand, MeasuredRun};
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
        Ok(ScalingResults {
            quadratic_by_design: self.growths(&[ScaledProgram::QUADRATIC])?,
            growths: self.growths(&ScaledProgram::ALL)?,
        })
    }

    fn growths(&self, programs: &[ScaledProgram]) -> Result<Vec<SubjectGrowth>, TaskFailure> {
        let runs = programs
            .iter()
            .flat_map(|program| program.sizes().map(|size| self.written_run(program, size)))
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

    fn written_run(
        &self,
        program: &ScaledProgram,
        size: usize,
    ) -> Result<MeasuredRun, TaskFailure> {
        let entry = program.entry_path(&self.programs, size, &self.extension);
        program.files(size).write_as(&entry)?;
        Ok(MeasuredRun::new(MeasuredCommand::Emit, entry))
    }
}

pub struct ScalingResults {
    quadratic_by_design: Vec<SubjectGrowth>,
    growths: Vec<SubjectGrowth>,
}

impl ScalingResults {
    const TABLE_HEADER: [&'static str; 6] = ["Program", "Count", "N", "2N", "4N", "Exponent"];

    pub fn table(&self) -> String {
        let mut table = MarkdownTable::new(&Self::TABLE_HEADER);
        self.growths
            .iter()
            .chain(&self.quadratic_by_design)
            .for_each(|subject| table.push(subject.cells()));
        table.to_string()
    }

    pub fn check(&self, known: &[KnownSlowdown]) -> Result<String, TaskFailure> {
        self.require_quadratic_growth_seen()?;
        ScalingVerdict::new(&self.growths, known).check()
    }

    fn require_quadratic_growth_seen(&self) -> Result<(), TaskFailure> {
        match ScalingVerdict::new(&self.quadratic_by_design, &[]).check() {
            Ok(_) => Err(ScalingFailure::QuadraticGrowthMissed {
                program: ScaledProgram::QUADRATIC.name(),
            }
            .into()),
            Err(_) => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::fs;

    use super::*;
    use crate::bench::{Counters, GatedCounters, Measurement, ProfiledRun, RunOutcome};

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
            let growths = self.tests.growths(programs).unwrap();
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

    #[test]
    fn fails_when_the_quadratic_program_looks_linear() {
        let fixture = ScalingFixture::new("blind");
        let results = ScalingResults {
            quadratic_by_design: fixture.tests.growths(&[ScaledProgram::CALL_CHAIN]).unwrap(),
            growths: Vec::new(),
        };
        let failure = results.check(&[]).unwrap_err().to_string();
        assert!(failure.contains("cannot see a slowdown"), "{failure}");
    }
}
