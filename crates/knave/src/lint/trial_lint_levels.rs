use crate::diagnostic::DiagnosticCode;
use crate::project::LintLevel;

#[derive(Clone, Copy)]
pub struct TrialLintLevels {
    needless_type: LintLevel,
    needless_derive: LintLevel,
}

impl TrialLintLevels {
    pub fn read(level_of: impl Fn(&DiagnosticCode) -> LintLevel) -> Self {
        Self {
            needless_type: level_of(&DiagnosticCode::NEEDLESS_TYPE),
            needless_derive: level_of(&DiagnosticCode::NEEDLESS_DERIVE),
        }
    }

    pub fn needless_type(&self) -> LintLevel {
        self.needless_type
    }

    pub fn needless_derive(&self) -> LintLevel {
        self.needless_derive
    }
}
