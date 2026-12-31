use std::rc::Rc;

use super::level_words::LevelWords;
use super::lint_defaults::LintDefaults;
use super::lint_level::LintLevel;
use super::lint_threshold::LintThreshold;
use crate::diagnostic::DiagnosticCode;

#[derive(Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct LintVocabulary {
    words: LevelWords,
    defaults: LintDefaults,
}

impl LintVocabulary {
    pub(super) fn new(words: LevelWords, defaults: LintDefaults) -> Self {
        Self { words, defaults }
    }

    pub fn level_of(&self, code: &DiagnosticCode, written: Option<LintLevel>) -> LintLevel {
        written.unwrap_or_else(|| self.defaults.setting_of(code).level)
    }

    pub fn threshold_of(
        &self,
        code: &DiagnosticCode,
        written: Option<LintThreshold>,
    ) -> Option<LintThreshold> {
        written.or_else(|| self.defaults.setting_of(code).threshold)
    }

    pub(super) fn reporting_level_of(&self, code: &DiagnosticCode) -> LintLevel {
        match self.level_of(code, None) {
            LintLevel::Allow => LintLevel::Warn,
            reporting => reporting,
        }
    }

    pub(super) fn level_named(&self, word: &str) -> Option<LintLevel> {
        self.words.level_named(word)
    }

    pub(super) fn word_of(&self, level: LintLevel) -> &str {
        self.words.word_of(level)
    }

    pub(super) fn level_words(&self) -> Vec<Rc<str>> {
        self.words.words()
    }
}
