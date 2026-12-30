use super::embedded_prelude::EmbeddedPrelude;
use super::exit_status::ExitStatus;
use super::folder_lint::FolderLint;
use super::loaded_programs::LoadedPrograms;
use super::path_scope::PathScope;
use super::probe_mode::ProbeMode;
use super::program_file::ProgramFile;
use super::project_program::{ProgramRefusal, ProjectProgram};
use super::project_roles::ProjectRoles;
use super::terminal::Terminal;
use super::trial_runs::TrialRuns;
use super::walked_files::WalkedFiles;
use crate::diagnostic::Diagnostics;
use crate::expand::Program;
use crate::lint::{
    LintedProgram, Linter, ProgramWarnings, ProjectFiles, ProjectReads, ProjectWarnings,
    RuleFailure, RuleProgram, TestOnlyExports, TrialLintLevels, TrialLints,
};
use crate::ownership::EnforcedOwnership;
use crate::types::TypedProgram;

pub struct LintedPrograms {
    checked: Vec<CheckedProgram>,
    failure: Option<ExitStatus>,
    roles: Option<ProjectRoles>,
    walked: Option<WalkedFiles>,
}

struct CheckedProgram {
    file: ProgramFile,
    program: Program,
    typed: TypedProgram,
    warnings: Diagnostics,
}

impl LintedPrograms {
    pub fn checked(terminal: &mut Terminal, mut loaded: LoadedPrograms, scope: &PathScope) -> Self {
        let roles = loaded.take_roles();
        let walked = loaded.take_walked_files();
        let (checked, failure) = loaded.passing(|program| Self::check(terminal, scope, program));
        Self {
            checked,
            failure,
            roles,
            walked,
        }
    }

    fn check(
        terminal: &mut Terminal,
        scope: &PathScope,
        loaded: Result<ProjectProgram, ProgramRefusal>,
    ) -> Result<CheckedProgram, ExitStatus> {
        loaded
            .and_then(|program| Self::check_loaded(terminal, program))
            .map_err(|refusal| {
                refusal.reported_by(|refusal| Self::report_refusal(terminal, scope, refusal))
            })
    }

    fn check_loaded(
        terminal: &mut Terminal,
        ProjectProgram { file, program }: ProjectProgram,
    ) -> Result<CheckedProgram, ProgramRefusal> {
        let mut typed = terminal
            .checking()
            .check_unreported::<EnforcedOwnership>(&program)?;
        let warnings = std::mem::take(&mut typed.warnings);
        Ok(CheckedProgram {
            file,
            program,
            typed,
            warnings,
        })
    }

    fn report_refusal(terminal: &Terminal, scope: &PathScope, refusal: Diagnostics) -> ExitStatus {
        let report = terminal.source_report();
        let shown = scope.without_outside_lints(report.sources(), refusal);
        report.lints().print(&shown)
    }

    pub fn failure(&self) -> Option<ExitStatus> {
        self.failure
    }

    pub fn warnings(
        mut self,
        terminal: &mut Terminal,
        probe_mode: ProbeMode,
    ) -> Result<Diagnostics, ExitStatus> {
        let mut rules = RuleProgram::new(EmbeddedPrelude::lint_rules());
        let lints = self.rule_lints(terminal, &mut rules)?;
        let agreed = self.agreed_warnings(terminal, lints);
        let mut warnings = match self.failure {
            Some(_) => agreed,
            None => self.with_trials(terminal, agreed, probe_mode),
        }
        .into_diagnostics();
        warnings.extend(self.folder_warnings(terminal, &rules)?);
        Ok(warnings)
    }

    fn folder_warnings(
        &self,
        terminal: &mut Terminal,
        rules: &RuleProgram,
    ) -> Result<Diagnostics, ExitStatus> {
        let Some(walked) = &self.walked else {
            return Ok(Diagnostics::default());
        };
        FolderLint::new(rules)
            .warnings(terminal, || walked.paths())
            .map_err(|failure| Self::report(terminal, &failure))
    }

    fn report(terminal: &Terminal, failure: &RuleFailure) -> ExitStatus {
        terminal.source_report().note(failure.report());
        ExitStatus::ProgramErrors
    }

    fn rule_lints(
        &self,
        terminal: &Terminal,
        rules: &mut RuleProgram,
    ) -> Result<Vec<Diagnostics>, ExitStatus> {
        let report = terminal.source_report();
        let failed = |failure: RuleFailure| Self::report(terminal, &failure);
        let files = self.files_of_whole_project(terminal);
        let test_only = files
            .as_ref()
            .map(|files| self.test_only_exports(ProjectReads::new(files, rules, report.sources())))
            .transpose()
            .map_err(failed)?;
        self.checked
            .iter()
            .map(|checked| {
                Linter::new(&checked.program, report.sources())
                    .with_test_only(test_only.as_ref())
                    .lint(rules)
                    .map_err(failed)
            })
            .collect()
    }

    fn files_of_whole_project(&self, terminal: &Terminal) -> Option<ProjectFiles> {
        let roles = self.roles.as_ref().filter(|_| self.failure.is_none())?;
        Some(roles.files(terminal.source_report().sources()))
    }

    fn test_only_exports<'f>(
        &self,
        mut reads: ProjectReads<'f, '_>,
    ) -> Result<TestOnlyExports<'f>, RuleFailure> {
        for checked in &self.checked {
            reads.add(&checked.program)?;
        }
        Ok(reads.into_test_only())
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

    fn with_trials(
        &mut self,
        terminal: &mut Terminal,
        agreed: ProjectWarnings,
        probe_mode: ProbeMode,
    ) -> ProjectWarnings {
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
        let mut runs = TrialRuns::new(terminal, files, probe_mode);
        agreed.with_trials(TrialLints::new(&mut runs, levels), &mut linted)
    }
}
