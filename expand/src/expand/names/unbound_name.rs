use std::rc::Rc;

use super::foreign_names::{ForeignNameHint, ForeignNames, ForeignTerm};
use super::similar_names::SimilarNames;
use super::written_use::WrittenUse;
use crate::core::Namespace;
use crate::diagnostic::Diagnostic;
use crate::expand::Expander;
use crate::expand::compile_time_check::MacroCodeTrial;
use crate::expand::problems::ExpandProblems;
use crate::reader::Symbol;
use crate::scope::Phase;
use crate::source::Span;

pub(super) struct UnboundName<'n> {
    symbol: &'n Symbol,
    namespace: Namespace,
    span: Span,
}

impl<'n> UnboundName<'n> {
    pub(super) fn new(symbol: &'n Symbol, namespace: Namespace, span: Span) -> Self {
        Self {
            symbol,
            namespace,
            span,
        }
    }

    pub(super) fn reported_with_suggestion(&self, expander: &mut Expander<'_>) -> Diagnostic {
        if expander.reports.naming.is_on_trial() {
            return self.reported(None);
        }
        let terms = self.foreign_terms(expander);
        if terms.is_empty() {
            return self.reported(self.similar_name(expander));
        }
        match ForeignNameHint::new(self.usable_terms(terms, expander)) {
            Some(hint) => hint.added_to(self.reported(None), self.span),
            None => self.reported(None),
        }
    }

    fn reported(&self, similar: Option<Rc<str>>) -> Diagnostic {
        ExpandProblems::unbound(self.symbol.name(), self.namespace, self.span, similar)
    }

    fn foreign_terms(&self, expander: &Expander<'_>) -> Vec<ForeignTerm> {
        ForeignNames::new(
            &expander.modules,
            &expander.tables.module_notes,
            expander.bindings(),
        )
        .terms(self.symbol, self.namespace)
    }

    fn similar_name(&self, expander: &Expander<'_>) -> Option<Rc<str>> {
        SimilarNames::new(
            &expander.modules,
            expander.bindings(),
            expander.context.module,
        )
        .closest(self.symbol, self.namespace)
    }

    fn usable_terms(
        &self,
        mut terms: Vec<ForeignTerm>,
        expander: &mut Expander<'_>,
    ) -> Vec<ForeignTerm> {
        if let Some(written) = self.macro_code_use(expander) {
            terms.retain(|term| MacroCodeTrial::new(expander, &written).runs(term.shared_name()));
        }
        terms
    }

    fn macro_code_use(&self, expander: &Expander<'_>) -> Option<WrittenUse> {
        let is_macro_code =
            expander.context.phase == Phase::CompileTime && self.namespace == Namespace::Value;
        is_macro_code.then(|| expander.reports.naming.use_of(self.symbol, self.span))
    }
}
