use rustc_hash::FxHashMap;

use super::embedded_prelude::EmbeddedPrelude;
use super::warned_lints::WarnedLints;
use crate::diagnostic::{CodeStage, Diagnostic, DiagnosticCode};
use crate::project::{LintLevel, LintTable, LintThreshold, RuleSetting};

#[derive(Clone, Default)]
pub struct LintLevels {
    settings: FxHashMap<DiagnosticCode, RuleSetting>,
    warned: WarnedLints,
}

impl LintLevels {
    pub fn of(table: &LintTable) -> Self {
        table
            .settings()
            .map(|(code, setting)| (code.clone(), setting))
            .collect()
    }

    pub(super) fn treating_warned(&self, warned: WarnedLints) -> Self {
        Self {
            settings: self.settings.clone(),
            warned,
        }
    }

    pub(super) fn level_of_lint(&self, diagnostic: &Diagnostic) -> Option<LintLevel> {
        diagnostic
            .code()
            .filter(|code| CodeStage::LINTS.contains(code))
            .map(|code| self.level_of(code))
    }

    pub(super) fn level_of(&self, code: &DiagnosticCode) -> LintLevel {
        let written = self.written(code).map(|setting| setting.level);
        let level = EmbeddedPrelude::project_vocabulary()
            .lints()
            .level_of(code, written);
        self.warned.applied_to(level)
    }

    pub(super) fn threshold_of(&self, code: &DiagnosticCode) -> Option<LintThreshold> {
        let written = self.written(code).and_then(|setting| setting.threshold);
        EmbeddedPrelude::project_vocabulary()
            .lints()
            .threshold_of(code, written)
    }

    fn written(&self, code: &DiagnosticCode) -> Option<RuleSetting> {
        self.settings.get(code).copied()
    }
}

impl<Setting: Into<RuleSetting>> FromIterator<(DiagnosticCode, Setting)> for LintLevels {
    fn from_iter<Settings: IntoIterator<Item = (DiagnosticCode, Setting)>>(
        settings: Settings,
    ) -> Self {
        Self {
            settings: settings
                .into_iter()
                .map(|(code, setting)| (code, setting.into()))
                .collect(),
            warned: WarnedLints::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::LintLevels;
    use crate::cli::warned_lints::WarnedLints;
    use crate::diagnostic::DiagnosticCode;
    use crate::project::LintLevel;

    #[test]
    fn an_unwritten_lint_takes_the_vocabulary_default() {
        let levels = LintLevels::default();
        assert_eq!(
            levels.level_of(&DiagnosticCode::NEEDLESS_TYPE),
            LintLevel::Allow
        );
    }

    #[test]
    fn a_written_warn_is_denied_when_warned_lints_fail() {
        let levels: LintLevels = [(DiagnosticCode::UNUSED_BINDING, LintLevel::Warn)]
            .into_iter()
            .collect();
        assert_eq!(
            levels
                .treating_warned(WarnedLints::Fail)
                .level_of(&DiagnosticCode::UNUSED_BINDING),
            LintLevel::Deny
        );
    }

    #[test]
    fn a_written_level_wins_over_the_vocabulary_default() {
        let levels: LintLevels = [(DiagnosticCode::NEEDLESS_TYPE, LintLevel::Deny)]
            .into_iter()
            .collect();
        assert_eq!(
            levels.level_of(&DiagnosticCode::NEEDLESS_TYPE),
            LintLevel::Deny
        );
    }
}
