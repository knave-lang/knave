use std::rc::Rc;

use crate::core::Keyword;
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

    pub(in crate::expand) fn bare_in(form: &Form) -> Self {
        let parts = form.as_list().unwrap_or_default().iter().skip(1);
        Self::in_parts(parts.filter(|part| part.as_symbol().is_some()))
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

    pub(super) fn into_all(self) -> impl Iterator<Item = Rc<str>> {
        self.keywords.into_iter().chain(self.plain)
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
