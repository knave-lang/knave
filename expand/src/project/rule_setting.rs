use super::lint_level::LintLevel;
use super::lint_threshold::LintThreshold;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct RuleSetting {
    pub level: LintLevel,
    pub threshold: Option<LintThreshold>,
}

impl From<LintLevel> for RuleSetting {
    fn from(level: LintLevel) -> Self {
        Self {
            level,
            threshold: None,
        }
    }
}
