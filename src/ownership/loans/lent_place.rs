use super::loan_kind::LoanKind;
use super::loan_place::LoanPlace;
use crate::core::{BindingArena, BindingId};
use crate::source::Span;

#[derive(Clone, Copy)]
pub struct LentPlace<'l> {
    place: &'l LoanPlace,
    kind: &'static dyn LoanKind,
    span: Span,
}

impl<'l> LentPlace<'l> {
    pub fn new(place: &'l LoanPlace, kind: &'static dyn LoanKind, span: Span) -> Self {
        Self { place, kind, span }
    }

    pub fn named(&self, bindings: &BindingArena) -> String {
        self.place.named(bindings)
    }

    pub fn span(&self) -> Span {
        self.span
    }

    pub fn place(&self) -> &'l LoanPlace {
        self.place
    }

    pub fn is_mutable(&self) -> bool {
        self.kind.is_exclusive()
    }

    pub fn root(&self) -> BindingId {
        self.place.root()
    }
}
