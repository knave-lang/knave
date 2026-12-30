use rustc_hash::FxHashMap;

use super::embedded_prelude::EmbeddedPrelude;
use super::lint_setting::LintSetting;
use crate::diagnostic::{CodeStage, Diagnostic, DiagnosticCode};
use crate::project::{LintLevel, LintTable, LintThreshold, RuleSetting};

#[derive(Clone, Default)]
pub struct LintLevels {
    settings: FxHashMap<DiagnosticCode, RuleSetting>,
}

impl LintLevels {
    pub fn of(table: &LintTable) -> Self {
        table
            .settings()
            .map(|(code, setting)| (code.clone(), setting))
            .collect()
    }

    pub fn allowing_every_lint() -> Self {
        let lints = CodeStage::LINTS.codes();
        lints.map(|(_, code)| (code, LintLevel::Allow)).collect()
    }

    pub(super) fn is_empty(&self) -> bool {
        self.settings.is_empty()
    }

    pub(super) fn setting_of(&self, diagnostic: &Diagnostic) -> Option<LintSetting> {
        let code = diagnostic
            .code()
            .filter(|code| CodeStage::LINTS.contains(code))?;
        Some(
            self.level_of(code)
                .map_or(LintSetting::Unset, LintSetting::Level),
        )
    }

    pub(super) fn level_of(&self, code: &DiagnosticCode) -> Option<LintLevel> {
        EmbeddedPrelude::project_vocabulary()
            .lints()
            .level_of(code, self.written(code).map(|setting| setting.level))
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
        }
    }
}

#[cfg(test)]
mod tests {
    use super::LintLevels;
    use crate::diagnostic::DiagnosticCode;
    use crate::project::LintLevel;

    #[test]
    fn an_unwritten_lint_takes_the_vocabulary_default() {
        let levels = LintLevels::default();
        assert_eq!(
            levels.level_of(&DiagnosticCode::NEEDLESS_TYPE),
            Some(LintLevel::Allow)
        );
    }

    #[test]
    fn a_written_level_wins_over_the_vocabulary_default() {
        let levels: LintLevels = [(DiagnosticCode::NEEDLESS_TYPE, LintLevel::Deny)]
            .into_iter()
            .collect();
        assert_eq!(
            levels.level_of(&DiagnosticCode::NEEDLESS_TYPE),
            Some(LintLevel::Deny)
        );
    }

    #[test]
    fn allowing_every_lint_allows_a_lint_with_no_default() {
        let levels = LintLevels::allowing_every_lint();
        assert_eq!(
            levels.level_of(&DiagnosticCode::UNREACHABLE_ARM),
            Some(LintLevel::Allow)
        );
    }

    #[test]
    fn a_lint_with_no_default_and_no_written_level_has_none() {
        let levels = LintLevels::default();
        assert_eq!(levels.level_of(&DiagnosticCode::UNUSED_BINDING), None);
    }
}
