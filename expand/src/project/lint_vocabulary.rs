use std::rc::Rc;

use super::level_words::LevelWords;
use super::lint_defaults::{LintDefaultProblem, LintDefaults};
use super::lint_level::LintLevel;
use super::lint_threshold::LintThreshold;
use crate::diagnostic::DiagnosticCode;
use crate::reader::Form;

#[derive(Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct LintVocabulary {
    words: LevelWords,
    defaults: LintDefaults,
}

impl LintVocabulary {
    pub(super) fn new(words: LevelWords) -> Self {
        Self {
            words,
            defaults: LintDefaults::default(),
        }
    }

    pub fn level_of(&self, code: &DiagnosticCode, written: Option<LintLevel>) -> Option<LintLevel> {
        written.or_else(|| self.defaults.setting_of(code).map(|setting| setting.level))
    }

    pub fn threshold_of(
        &self,
        code: &DiagnosticCode,
        written: Option<LintThreshold>,
    ) -> Option<LintThreshold> {
        written.or_else(|| self.defaults.setting_of(code)?.threshold)
    }

    pub(super) fn with_defaults(self, notes: &[Form]) -> Result<Self, LintDefaultProblem> {
        let defaults = LintDefaults::read(notes, &self.words)?;
        Ok(Self { defaults, ..self })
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
