use crate::diagnostic::Diagnostics;
use crate::source::Span;
use crate::types::problems::TypeProblems;

pub(super) enum Exhaustiveness {
    Missing { shown: Vec<String>, count: usize },
    OnlyWithGuards,
    Complete,
}

impl Exhaustiveness {
    pub(super) fn report(&self, span: Span, diagnostics: &mut Diagnostics) {
        if let Exhaustiveness::Missing { shown, count } = self {
            diagnostics.push(TypeProblems::non_exhaustive_match(shown, *count, span));
        }
    }

    pub(super) fn is_complete_without_guards(&self) -> bool {
        matches!(self, Exhaustiveness::Complete)
    }
}
