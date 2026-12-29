use std::rc::Rc;

use crate::core::{Keyword, QualifiedName};
use crate::reader::Form;

#[derive(Default)]
pub(in crate::expand) struct WrittenNames {
    keywords: Vec<Rc<str>>,
    plain: Vec<Rc<str>>,
}

impl WrittenNames {
    pub(in crate::expand) fn of(form: &Form) -> Self {
        Self::in_parts(form.as_list().unwrap_or_default().iter().skip(1))
    }

    pub(in crate::expand) fn first_of(form: &Form) -> Self {
        Self::in_parts(form.as_list().unwrap_or_default().iter().skip(1).take(1))
    }

    pub(in crate::expand) fn after_the_name_in(form: &Form) -> Self {
        Self::in_parts(form.as_list().unwrap_or_default().iter().skip(2))
    }

    pub(in crate::expand) fn into_keywords(self) -> Vec<Rc<str>> {
        self.keywords
    }

    pub(in crate::expand) fn into_plain(self) -> Vec<Rc<str>> {
        self.plain
    }

    pub(super) fn give(&self, name: &str) -> bool {
        let owner = QualifiedName::new(name).owner();
        self.hold(name) || owner.is_some_and(|owner| self.hold(owner))
    }

    fn hold(&self, name: &str) -> bool {
        let mut names = self.keywords.iter().chain(&self.plain);
        names.any(|written| **written == *name)
    }

    fn in_parts<'f>(parts: impl Iterator<Item = &'f Form>) -> Self {
        let mut names = Self::default();
        parts.for_each(|part| names.add_part(part));
        names
    }

    fn add_part(&mut self, part: &Form) {
        let named = (part.as_list()).map_or(Some(part), <[Form]>::first);
        let Some(symbol) = named.and_then(Form::as_symbol) else {
            return;
        };
        match Keyword::field_name(symbol.name()) {
            Some(keyword) => self.keywords.push(keyword.into()),
            None => self.plain.push(symbol.shared_name()),
        }
    }
}
