use super::lint_level::LintLevel;
use super::lint_level_problems::LintLevelProblems;
use super::lint_threshold::LintThreshold;
use super::lint_threshold_problems::LintThresholdProblems;
use super::lint_vocabulary::LintVocabulary;
use super::named_lint::NamedLint;
use super::rule_setting::RuleSetting;
use crate::diagnostic::{Diagnostics, Suggestion};
use crate::reader::{Form, FormKind, Number};
use crate::source::Span;

pub(super) struct RuleSettingReader<'r> {
    vocabulary: &'r LintVocabulary,
    problems: &'r mut Diagnostics,
    lint: NamedLint<'r>,
    level: LevelPart,
    threshold: Option<(LintThreshold, Span)>,
}

#[derive(Clone, Copy)]
enum LevelPart {
    Unwritten,
    Refused,
    Written(LintLevel, Span),
}

impl<'r> RuleSettingReader<'r> {
    pub(super) fn new(
        vocabulary: &'r LintVocabulary,
        problems: &'r mut Diagnostics,
        lint: NamedLint<'r>,
    ) -> Self {
        Self {
            vocabulary,
            problems,
            lint,
            level: LevelPart::Unwritten,
            threshold: None,
        }
    }

    pub(super) fn read(mut self, parts: &[Form]) -> Option<RuleSetting> {
        self.read_levels(parts);
        self.read_thresholds(parts);
        self.setting()
    }

    fn read_levels(&mut self, parts: &[Form]) {
        for part in parts {
            match part.kind() {
                FormKind::Symbol(symbol) => self.read_level(symbol.name(), part.span()),
                FormKind::Number(_) => {}
                FormKind::String(text) => self.refuse_level(part.span(), Some(text)),
                FormKind::List(_) => self.refuse_level(part.span(), None),
            }
        }
    }

    fn read_thresholds(&mut self, parts: &[Form]) {
        for part in parts {
            if let FormKind::Number(number) = part.kind() {
                self.read_threshold(number, part.span());
            }
        }
    }

    fn read_level(&mut self, word: &str, span: Span) {
        match (self.vocabulary.level_named(word), self.level) {
            (Some(_), LevelPart::Written(_, first)) => self
                .problems
                .push(LintLevelProblems::two_levels(span, first)),
            (Some(level), _) => self.level = LevelPart::Written(level, span),
            (None, _) => {
                let levels = self.vocabulary.level_words();
                self.problems
                    .push(LintLevelProblems::unknown_level(word, span, &levels));
                self.mark_level_refused();
            }
        }
    }

    fn refuse_level(&mut self, span: Span, text: Option<&str>) {
        let written = text.filter(|word| self.vocabulary.level_named(word).is_some());
        let levels = self.vocabulary.level_words();
        self.problems.push(LintLevelProblems::level_not_a_symbol(
            span, written, &levels,
        ));
        self.mark_level_refused();
    }

    fn mark_level_refused(&mut self) {
        if matches!(self.level, LevelPart::Unwritten) {
            self.level = LevelPart::Refused;
        }
    }

    fn read_threshold(&mut self, number: &Number, span: Span) {
        if self.vocabulary.threshold_of(self.lint.code, None).is_none() {
            return self.refuse_every_threshold(span);
        }
        match (LintThreshold::read(number), self.threshold) {
            (None, _) => self
                .problems
                .push(LintThresholdProblems::malformed(span, self.lint.name)),
            (Some(_), Some((_, first))) => self
                .problems
                .push(LintThresholdProblems::two_thresholds(span, first)),
            (Some(threshold), None) => self.threshold = Some((threshold, span)),
        }
    }

    fn refuse_every_threshold(&mut self, span: Span) {
        let level = match self.level {
            LevelPart::Written(level, _) => level,
            LevelPart::Refused | LevelPart::Unwritten => {
                self.vocabulary.reporting_level_of(self.lint.code)
            }
        };
        self.problems.push(LintThresholdProblems::taken_by_no_rule(
            span,
            self.lint.name,
            self.vocabulary.word_of(level),
        ));
    }

    fn setting(self) -> Option<RuleSetting> {
        let written = match self.level {
            LevelPart::Refused => return None,
            LevelPart::Unwritten => None,
            LevelPart::Written(level, _) => Some(level),
        };
        match self.threshold {
            None => written.map(RuleSetting::from),
            Some((threshold, span)) => {
                let level = self.vocabulary.level_of(self.lint.code, written);
                if level == LintLevel::Allow {
                    self.report_unread(span);
                    return None;
                }
                Some(RuleSetting {
                    level,
                    threshold: Some(threshold),
                })
            }
        }
    }

    fn report_unread(self, threshold: Span) {
        let reporting = self.vocabulary.reporting_level_of(self.lint.code);
        let word = self.vocabulary.word_of(reporting);
        let fix = match self.level {
            LevelPart::Written(_, level) => Suggestion::new(level, word),
            LevelPart::Refused | LevelPart::Unwritten => {
                Suggestion::new(threshold.start(), format!("{word} "))
            }
        };
        self.problems.push(LintThresholdProblems::unread(
            threshold,
            self.lint.name,
            fix,
        ));
    }
}
