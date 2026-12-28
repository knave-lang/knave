use super::lent_extent::LentExtent;
use super::loan_place::LoanPlace;
use crate::core::{BindingArena, BindingId};
use crate::source::Span;
use crate::types::TypedBinder;

#[derive(Clone, Copy)]
pub struct LentPlace<'l> {
    place: &'l LoanPlace,
    extent: LentExtent,
    span: Span,
}

impl<'l> LentPlace<'l> {
    pub fn new(place: &'l LoanPlace, extent: LentExtent, span: Span) -> Self {
        Self {
            place,
            extent,
            span,
        }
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

    pub fn source_order(&self) -> (usize, usize) {
        (self.span.source().index(), self.span.range().start)
    }

    pub fn needs(&self, local: &TypedBinder) -> bool {
        self.extent == LentExtent::Place && self.place.is_part_of(local)
    }

    pub fn root(&self) -> BindingId {
        self.place.root()
    }
}
