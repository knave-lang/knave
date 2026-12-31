use std::rc::Rc;

use super::entry::{ForeignAdvice, ForeignEntry};
use crate::diagnostic::{Diagnostic, Suggestion};
use crate::language::Language;
use crate::source::Span;

pub(in crate::expand::names) struct ForeignTerm {
    name: Rc<str>,
    foreign_name: Rc<str>,
    advice: ForeignAdvice,
    languages: Vec<Rc<str>>,
}

impl ForeignTerm {
    pub(super) fn of(entry: &ForeignEntry) -> Self {
        Self {
            name: entry.term_name(),
            foreign_name: entry.stated_name(),
            advice: entry.advice().clone(),
            languages: vec![entry.language()],
        }
    }

    pub(in crate::expand::names) fn shared_name(&self) -> Rc<str> {
        Rc::clone(&self.name)
    }

    pub(super) fn add_language(&mut self, language: Rc<str>) {
        if !self.languages.contains(&language) {
            self.languages.push(language);
        }
    }

    fn shares_its_name(&self) -> bool {
        self.name == self.foreign_name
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

pub(in crate::expand::names) struct ForeignNameHint {
    first: ForeignTerm,
    others: Vec<ForeignTerm>,
}

impl ForeignNameHint {
    pub(in crate::expand::names) fn new(mut terms: Vec<ForeignTerm>) -> Option<Self> {
        terms.sort_by(|left, right| left.name.cmp(&right.name));
        let mut terms = terms.into_iter();
        Some(Self {
            first: terms.next()?,
            others: terms.collect(),
        })
    }

    pub(in crate::expand::names) fn added_to(
        &self,
        diagnostic: Diagnostic,
        unknown: Span,
    ) -> Diagnostic {
        if !self.others.is_empty() {
            return diagnostic.with_help(self.choices());
        }
        match &self.first.advice {
            ForeignAdvice::Rename { purpose } => diagnostic.with_suggestion(
                self.renaming(purpose.as_deref()),
                Suggestion::new(unknown, self.first.name.to_string()),
            ),
            ForeignAdvice::Help(help) if self.first.shares_its_name() => {
                diagnostic.with_help(self.difference(help))
            }
            ForeignAdvice::Help(help) => diagnostic.with_help(self.absence(help)),
        }
    }

    fn renaming(&self, purpose: Option<&str>) -> String {
        let (language, foreign, name) =
            (Language::NAME, &self.first.foreign_name, &self.first.name);
        match purpose {
            Some(purpose) => format!(
                "to {purpose}, {language} uses `{name}`, which {} {} `{foreign}`",
                self.first.listed_languages(),
                self.first.verb("calls", "call"),
            ),
            None => format!(
                "{language} calls {} `{foreign}` `{name}`",
                self.first.owning_languages(),
            ),
        }
    }

    fn absence(&self, help: &str) -> String {
        format!(
            "{} has no `{}`, which {} {}: {help}",
            Language::NAME,
            self.first.foreign_name,
            self.first.listed_languages(),
            self.first.verb("uses", "use"),
        )
    }

    fn difference(&self, help: &str) -> String {
        format!(
            "{}'s `{}` differs from {}: {help}",
            Language::NAME,
            self.first.name,
            self.first.owning_languages(),
        )
    }

    fn choices(&self) -> String {
        let choices = std::iter::once(&self.first)
            .chain(&self.others)
            .map(|term| format!("`{}` ({})", term.name, term.listed_languages()));
        format!(
            "{} has more than one name for `{}`: {}",
            Language::NAME,
            self.first.foreign_name,
            ForeignTerm::listed(choices),
        )
    }
}
