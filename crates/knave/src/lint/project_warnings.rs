use super::agreed_warnings::AgreedWarnings;
use super::linted_program::LintedProgram;
use super::program_run::ProgramRun;
use super::program_warnings::ProgramWarnings;
use super::trial_lints::TrialLints;
use crate::diagnostic::Diagnostics;
use crate::source::SourceMap;

pub struct ProjectWarnings {
    warnings: Diagnostics,
}

impl ProjectWarnings {
    pub fn agreed(sources: &SourceMap, programs: Vec<ProgramWarnings<'_>>) -> Self {
        Self {
            warnings: AgreedWarnings::new(sources).of(programs),
        }
    }

    pub fn with_trials<Run: ProgramRun>(
        mut self,
        mut trials: TrialLints<'_, Run>,
        programs: &mut [LintedProgram<'_>],
    ) -> Self {
        self.warnings.extend(trials.warnings(programs));
        self
    }

    pub fn into_diagnostics(self) -> Diagnostics {
        self.warnings
    }
}
