use super::loan_origin::LoanOrigin;
use super::loan_place::LoanPlace;
use crate::core::{BindingArena, BindingId};
use crate::source::Span;

#[derive(Clone, Copy)]
pub struct LentPlace<'l> {
    place: &'l LoanPlace,
    span: Span,
    origin: LoanOrigin,
}

impl<'l> LentPlace<'l> {
    pub fn new(place: &'l LoanPlace, span: Span) -> Self {
        Self {
            place,
            span,
            origin: LoanOrigin::WrittenBorrow,
        }
    }

    pub fn lent_by(self, origin: LoanOrigin) -> Self {
        Self { origin, ..self }
    }

    pub fn is_captured(&self) -> bool {
        self.origin == LoanOrigin::Capture
    }

    pub fn named(&self, bindings: &BindingArena) -> String {
        self.place.named(bindings)
    }

    pub fn span(&self) -> Span {
        self.span
    }

    pub fn overlaps(&self, place: &LoanPlace) -> bool {
        self.place.overlaps(place)
    }

    pub fn root(&self) -> BindingId {
        self.place.root()
    }
}
