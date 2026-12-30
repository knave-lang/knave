use std::rc::Rc;

use super::level_words::LevelWords;
use super::lint_defaults::{LintDefaultProblem, LintDefaults};
use super::lint_level::LintLevel;
use super::lint_threshold::LintThreshold;
use super::rule_setting::RuleSetting;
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

    pub fn level_of(&self, code: &DiagnosticCode, written: Option<LintLevel>) -> LintLevel {
        written.unwrap_or_else(|| self.default_of(code).level)
    }

    pub fn threshold_of(
        &self,
        code: &DiagnosticCode,
        written: Option<LintThreshold>,
    ) -> Option<LintThreshold> {
        written.or_else(|| self.default_of(code).threshold)
    }

    fn default_of(&self, code: &DiagnosticCode) -> RuleSetting {
        self.defaults
            .setting_of(code)
            .expect("every lint states its default")
    }

    pub(super) fn with_defaults(self, notes: &[Form]) -> Result<Self, LintDefaultProblem> {
        let defaults = LintDefaults::read(notes, &self.words)?.stating_every_lint()?;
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
