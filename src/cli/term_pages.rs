use super::expanded_page::ExpandedPage;
use crate::core::{Expr, ModulePath};
use crate::diagnostic::Diagnostics;
use crate::expand::ExpansionSession;
use crate::modules::{EmbeddedModules, PublicPrelude};
use crate::reader::Form;
use crate::source::SourceId;

pub struct TermPages<'a, 's> {
    session: &'a mut ExpansionSession<'s>,
}

impl<'a, 's> TermPages<'a, 's> {
    const CALL_SOURCE: &'static str = "<term page>";
    const UNBOUND_TERM_MACROS: [&'static str; 2] = ["rule-page-part", "kernel-page-part"];
    const EXPLANATION_MACRO: &'static str = "lint-explanation";

    pub fn new(session: &'a mut ExpansionSession<'s>) -> Self {
        Self { session }
    }

    pub fn term_page(
        &mut self,
        term: &Form,
        source: SourceId,
    ) -> Result<ExpandedPage, Diagnostics> {
        match self.unbound_term_page(term)? {
            Some(page) => Ok(page),
            None => ExpandedPage::expand(self.session, term, source),
        }
    }

    fn unbound_term_page(&mut self, term: &Form) -> Result<Option<ExpandedPage>, Diagnostics> {
        let unbound = self.session.binding(term).is_none();
        let Some(name) = term.as_symbol().filter(|_| unbound) else {
            return Ok(None);
        };
        for lookup in Self::UNBOUND_TERM_MACROS {
            let page = self.page(|part| format!("({lookup} {part} {})", name.name()))?;
            if page.is_some() {
                return Ok(page);
            }
        }
        Ok(None)
    }

    pub fn documented_explanation(&mut self, name: &str) -> Result<Option<String>, Diagnostics> {
        let paths = PublicPrelude::paths().join(" ");
        let call = format!("({} {name} ({paths}))", Self::EXPLANATION_MACRO);
        let explanation = self.expand(&call)?;
        Ok(ExpandedPage::literal(&explanation)
            .filter(|text| !text.is_empty())
            .map(str::to_string))
    }

    fn page(&mut self, call: impl Fn(&str) -> String) -> Result<Option<ExpandedPage>, Diagnostics> {
        let header = self.expand(&call(ExpandedPage::HEADER_MACRO))?;
        if ExpandedPage::literal(&header).is_some_and(str::is_empty) {
            return Ok(None);
        }
        let body = self.expand(&call(ExpandedPage::BODY_MACRO))?;
        Ok(Some(ExpandedPage::new(header, body)))
    }

    fn expand(&mut self, call: &str) -> Result<Expr, Diagnostics> {
        let source = self.session.add_source(Self::CALL_SOURCE, call);
        let form = self.session.read(source)?.remove(0);
        self.session
            .expression_in(&ModulePath::new(EmbeddedModules::DOCUMENTATION), form)
    }
}
