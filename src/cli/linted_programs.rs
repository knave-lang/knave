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
    AgreedWarnings, LintedProgram, Linter, ProgramWarnings, RuleFailure, RuleProgram,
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
        let needless_forms = match self.failure {
            Some(_) => Diagnostics::default(),
            None => self.needless_forms(terminal),
        };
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
        let mut warnings = AgreedWarnings::new(terminal.source_report().sources()).of(programs);
        warnings.extend(needless_forms);
        Ok(warnings)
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

    fn needless_forms(&mut self, terminal: &mut Terminal) -> Diagnostics {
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
        TrialLints::new(&mut runs, levels).warnings(&mut linted)
    }
}
