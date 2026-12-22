use super::embedded_prelude::EmbeddedPrelude;
use super::exit_status::ExitStatus;
use super::loaded_programs::LoadedPrograms;
use super::program_file::ProgramFile;
use super::project_program::ProjectProgram;
use super::terminal::Terminal;
use super::trial_runs::TrialRuns;
use crate::diagnostic::Diagnostics;
use crate::expand::Program;
use crate::lint::{
    LintedProgram, Linter, ProgramWarnings, ProjectWarnings, RuleFailure, RuleProgram,
    TrialLintLevels, TrialLints,
};
use crate::types::TypedProgram;

pub struct LintedPrograms {
    checked: Vec<CheckedProgram>,
    failure: Option<ExitStatus>,
}

struct CheckedProgram {
    file: ProgramFile,
    program: Program,
    typed: TypedProgram,
    warnings: Diagnostics,
}

impl LintedPrograms {
    pub fn checked(terminal: &mut Terminal, loaded: LoadedPrograms) -> Self {
        let (checked, failure) = loaded.passing(|program| Self::check(terminal, program));
        Self { checked, failure }
    }

    fn check(
        terminal: &mut Terminal,
        ProjectProgram { file, program }: ProjectProgram,
    ) -> Result<CheckedProgram, ExitStatus> {
        let mut typed = terminal.checking().check_keeping_warnings(&program)?;
        let warnings = std::mem::take(&mut typed.warnings);
        Ok(CheckedProgram {
            file,
            program,
            typed,
            warnings,
        })
    }

    pub fn failure(&self) -> Option<ExitStatus> {
        self.failure
    }

    pub fn warnings(mut self, terminal: &mut Terminal) -> Result<Diagnostics, ExitStatus> {
        let lints = self.rule_lints(terminal)?;
        let agreed = self.agreed_warnings(terminal, lints);
        let warnings = match self.failure {
            Some(_) => agreed,
            None => self.with_trials(terminal, agreed),
        };
        Ok(warnings.into_diagnostics())
    }

    fn rule_lints(&self, terminal: &Terminal) -> Result<Vec<Diagnostics>, ExitStatus> {
        let report = terminal.source_report();
        let failed = |failure: RuleFailure| {
            report.note(failure.report());
            ExitStatus::ProgramErrors
        };
        let mut rules = RuleProgram::expand_on(EmbeddedPrelude::state()).map_err(failed)?;
        self.checked
            .iter()
            .map(|checked| {
                Linter::new(&checked.program, report.sources())
                    .lint(&mut rules)
                    .map_err(failed)
            })
            .collect()
    }

    fn agreed_warnings(&self, terminal: &Terminal, lints: Vec<Diagnostics>) -> ProjectWarnings {
        let programs = self
            .checked
            .iter()
            .zip(lints)
            .map(|(checked, lints)| {
                let mut warnings = checked.warnings.clone();
                warnings.extend(lints);
                ProgramWarnings {
                    program: &checked.program,
                    warnings,
                }
            })
            .collect();
        ProjectWarnings::agreed(terminal.source_report().sources(), programs)
    }

    fn with_trials(&mut self, terminal: &mut Terminal, agreed: ProjectWarnings) -> ProjectWarnings {
        let lints = terminal.source_report().lints();
        let levels = TrialLintLevels::read(|code| lints.level_of(code));
        let (files, mut linted): (Vec<&ProgramFile>, Vec<LintedProgram<'_>>) = self
            .checked
            .iter_mut()
            .map(|checked| {
                let linted = LintedProgram {
                    program: &mut checked.program,
                    declared: &checked.typed,
                };
                (&checked.file, linted)
            })
            .unzip();
        let mut runs = TrialRuns::new(terminal, files);
        agreed.with_trials(TrialLints::new(&mut runs, levels), &mut linted)
    }
}
