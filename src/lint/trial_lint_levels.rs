use crate::diagnostic::DiagnosticCode;
use crate::project::LintLevel;

#[derive(Clone, Copy)]
pub struct TrialLintLevels {
    pub needless_type: Option<LintLevel>,
    pub needless_derive: Option<LintLevel>,
}

impl TrialLintLevels {
    pub fn read(level_of: impl Fn(&DiagnosticCode) -> Option<LintLevel>) -> Self {
        Self {
            needless_type: level_of(&DiagnosticCode::NEEDLESS_TYPE),
            needless_derive: level_of(&DiagnosticCode::NEEDLESS_DERIVE),
        }
    }
}
