use super::linted_program::LintedProgram;
use super::needless_derive_lint::NeedlessDeriveLint;
use super::needless_type_lint::NeedlessTypeLint;
use super::program_run::ProgramRun;
use super::trial_lint_levels::TrialLintLevels;
use crate::diagnostic::Diagnostics;

pub struct TrialLints<'r, Run: ProgramRun> {
    run: &'r mut Run,
    levels: TrialLintLevels,
}

impl<'r, Run: ProgramRun> TrialLints<'r, Run> {
    pub fn new(run: &'r mut Run, levels: TrialLintLevels) -> Self {
        Self { run, levels }
    }

    pub fn warnings(&mut self, programs: &mut [LintedProgram<'_>]) -> Diagnostics {
        let mut warnings =
            NeedlessTypeLint::new(&mut *self.run).warnings(self.levels.needless_type(), programs);
        warnings.extend(
            NeedlessDeriveLint::new(&mut *self.run)
                .warnings(self.levels.needless_derive(), programs),
        );
        warnings
    }
}
