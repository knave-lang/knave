use std::path::PathBuf;
use std::process::Command;

use knave_expand::diagnostic::DiagnosticCode;
use knave_expand::language::Language;

use super::program_work::ProgramWork;
use super::work_ratio::WorkRatio;
use crate::failure::TaskFailure;
use crate::footprint::finished_process::FinishedProcess;
use crate::footprint::front_end::FrontEnd;

pub struct LonePrograms<'a> {
    front_end: &'a FrontEnd,
    directory: PathBuf,
}

pub struct ComputeFootprint {
    pub work_ratio: f64,
    pub refused_programs: Vec<&'static str>,
}

impl<'a> LonePrograms<'a> {
    const IDLE: &'static str = "hello";
    const COMPUTE_BOUND: [&'static str; 3] = ["fib", "loop_sum", "vectors"];
    const RUNS: usize = 5;

    pub fn new(front_end: &'a FrontEnd, directory: PathBuf) -> Self {
        Self {
            front_end,
            directory,
        }
    }

    pub fn start_up_milliseconds(&self) -> Result<f64, TaskFailure> {
        self.front_end_milliseconds("interpret", Self::IDLE)
    }

    pub fn compute(&self) -> Result<ComputeFootprint, TaskFailure> {
        let compiled_start_up_milliseconds = self.compiled_milliseconds(Self::IDLE)?;
        let mut works = Vec::new();
        let mut refused_programs = Vec::new();
        for program in Self::COMPUTE_BOUND {
            match self.is_refused(program)? {
                true => refused_programs.push(program),
                false => works.push(self.work_of(program, compiled_start_up_milliseconds)?),
            }
        }
        Ok(ComputeFootprint {
            work_ratio: WorkRatio::summed_over(&works)?,
            refused_programs,
        })
    }

    fn is_refused(&self, program: &str) -> Result<bool, TaskFailure> {
        let source = Language::file_name(program);
        let interpreted = self
            .front_end
            .finish(&["interpret", &source], &self.directory)?;
        Ok(interpreted.reports(&DiagnosticCode::UNINTERPRETED_FORM))
    }

    fn work_of(
        &self,
        program: &str,
        compiled_start_up_milliseconds: f64,
    ) -> Result<ProgramWork, TaskFailure> {
        let check = self.front_end_milliseconds("check", program)?;
        Ok(ProgramWork {
            interpreted_milliseconds: self.front_end_milliseconds("interpret", program)? - check,
            compiled_milliseconds: self.compiled_milliseconds(program)?
                - compiled_start_up_milliseconds,
        })
    }

    fn front_end_milliseconds(&self, command: &str, program: &str) -> Result<f64, TaskFailure> {
        let source = Language::file_name(program);
        Self::least_milliseconds(|| self.front_end.finish(&[command, &source], &self.directory))
    }

    fn compiled_milliseconds(&self, program: &str) -> Result<f64, TaskFailure> {
        let binary = self.build(program)?;
        Self::least_milliseconds(|| FinishedProcess::run(Command::new(&binary)))
    }

    fn build(&self, program: &str) -> Result<PathBuf, TaskFailure> {
        let source = Language::file_name(program);
        let command_line = ["build", &source, "--output", program];
        self.front_end.run_all(&[&command_line], &self.directory)?;
        Ok(self.directory.join(program))
    }

    fn least_milliseconds(
        run: impl Fn() -> Result<FinishedProcess, TaskFailure>,
    ) -> Result<f64, TaskFailure> {
        (0..Self::RUNS).try_fold(f64::INFINITY, |least, _| {
            let usage = run()?.into_usage()?;
            Ok(least.min(usage.cpu_milliseconds()))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::footprint::fake_front_end::FakeFrontEnd;

    #[test]
    fn compares_the_programs_that_the_interpreter_runs() {
        let fake = FakeFrontEnd::new("lone-programs");
        let front_end = fake.front_end();
        let compute = LonePrograms::new(&front_end, fake.directory().to_path_buf())
            .compute()
            .unwrap();
        assert_eq!(compute.refused_programs, ["vectors"]);
        assert!(compute.work_ratio > 1.0, "{}", compute.work_ratio);
    }
}
