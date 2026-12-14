use crate::diagnostic::DiagnosticCode;
use crate::project::LintLevel;

#[derive(Clone, Copy)]
pub struct TrialLintLevels {
    needless_type: Option<LintLevel>,
    needless_derive: Option<LintLevel>,
}

impl TrialLintLevels {
    pub fn read(level_of: impl Fn(&DiagnosticCode) -> Option<LintLevel>) -> Self {
        Self {
            needless_type: level_of(&DiagnosticCode::NEEDLESS_TYPE),
            needless_derive: level_of(&DiagnosticCode::NEEDLESS_DERIVE),
        }
    }

    pub fn needless_type(&self) -> Option<LintLevel> {
        self.needless_type
    }

    pub fn needless_derive(&self) -> Option<LintLevel> {
        self.needless_derive
    }
}
