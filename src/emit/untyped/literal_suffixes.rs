use rustc_hash::FxHashSet;

use crate::emit::rust_fallback::RustFallback;
use crate::source::Span;
use crate::types::TypedExpr;

#[derive(Default)]
pub(in crate::emit) struct LiteralSuffixes {
    literals: FxHashSet<Span>,
}

impl LiteralSuffixes {
    pub(in crate::emit) fn new(literals: FxHashSet<Span>) -> Self {
        Self { literals }
    }

    pub(in crate::emit) fn with(mut self, literals: Vec<Span>) -> Self {
        self.literals.extend(literals);
        self
    }

    pub(in crate::emit) fn contain(&self, literal: &TypedExpr) -> bool {
        self.literals.contains(&literal.span)
    }

    pub(in crate::emit) fn state_the_type_of(&self, literal: &TypedExpr) -> bool {
        self.contain(literal) || RustFallback::gives_the_type_of(literal)
    }
}
