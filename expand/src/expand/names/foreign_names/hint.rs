use std::rc::Rc;

use super::entry::{ForeignAdvice, ForeignEntry};
use crate::diagnostic::{Diagnostic, Suggestion};
use crate::language::Language;
use crate::source::Span;

pub(super) struct ForeignTerm {
    name: Rc<str>,
    advice: ForeignAdvice,
    languages: Vec<Rc<str>>,
}

impl ForeignTerm {
    pub(super) fn of(entry: ForeignEntry) -> Self {
        Self {
            name: entry.term.shared_name(),
            advice: entry.advice,
            languages: vec![entry.language],
        }
    }

    pub(super) fn add_language(&mut self, language: Rc<str>) {
        if !self.languages.contains(&language) {
            self.languages.push(language);
        }
    }

    fn listed_languages(&self) -> String {
        Self::listed(self.languages.iter().map(|language| language.to_string()))
    }

    fn owning_languages(&self) -> String {
        Self::listed(
            self.languages
                .iter()
                .map(|language| format!("{language}'s")),
        )
    }

    fn verb(&self, of_one: &'static str, of_several: &'static str) -> &'static str {
        if self.languages.len() == 1 {
            of_one
        } else {
            of_several
        }
    }

    fn listed(items: impl Iterator<Item = String>) -> String {
        let mut items: Vec<String> = items.collect();
        let last = items.pop().unwrap_or_default();
        if items.is_empty() {
            last
        } else {
            format!("{} and {last}", items.join(", "))
        }
    }
}

pub(super) struct ForeignNameHint {
    unknown: Rc<str>,
    first: ForeignTerm,
    others: Vec<ForeignTerm>,
}

impl ForeignNameHint {
    pub(super) fn new(unknown: Rc<str>, mut terms: Vec<ForeignTerm>) -> Option<Self> {
        terms.sort_by(|left, right| left.name.cmp(&right.name));
        let mut terms = terms.into_iter();
        Some(Self {
            unknown,
            first: terms.next()?,
            others: terms.collect(),
        })
    }

    pub(super) fn added_to(&self, diagnostic: Diagnostic, unknown: Span) -> Diagnostic {
        if !self.others.is_empty() {
            return diagnostic.with_help(self.choices());
        }
        match &self.first.advice {
            ForeignAdvice::Rename { purpose } => diagnostic.with_suggestion(
                self.renaming(purpose.as_deref()),
                Suggestion::new(unknown, self.first.name.to_string()),
            ),
            ForeignAdvice::Help(help) => diagnostic.with_help(self.absence(help)),
        }
    }

    fn renaming(&self, purpose: Option<&str>) -> String {
        let (language, unknown, name) = (Language::NAME, &self.unknown, &self.first.name);
        match purpose {
            Some(purpose) => format!(
                "to {purpose}, {language} uses `{name}`, which {} {} `{unknown}`",
                self.first.listed_languages(),
                self.first.verb("calls", "call"),
            ),
            None => format!(
                "{language} calls {} `{unknown}` `{name}`",
                self.first.owning_languages(),
            ),
        }
    }

    fn absence(&self, help: &str) -> String {
        format!(
            "{} has no `{}`, which {} {}: {help}",
            Language::NAME,
            self.unknown,
            self.first.listed_languages(),
            self.first.verb("uses", "use"),
        )
    }

    fn choices(&self) -> String {
        let choices = std::iter::once(&self.first)
            .chain(&self.others)
            .map(|term| format!("`{}` ({})", term.name, term.listed_languages()));
        format!(
            "{} has more than one name for `{}`: {}",
            Language::NAME,
            self.unknown,
            ForeignTerm::listed(choices),
        )
    }
}
