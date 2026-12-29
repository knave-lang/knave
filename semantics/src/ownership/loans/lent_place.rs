use super::lent_extent::LentExtent;
use super::loan_kind::LoanKind;
use super::loan_place::LoanPlace;
use crate::core::{BindingArena, BindingId};
use crate::source::Span;
use crate::types::TypedBinder;

#[derive(Clone, Copy)]
pub struct LentPlace<'l> {
    place: &'l LoanPlace,
    kind: &'static dyn LoanKind,
    extent: LentExtent,
    span: Span,
}

impl<'l> LentPlace<'l> {
    pub fn new(
        place: &'l LoanPlace,
        (kind, extent): (&'static dyn LoanKind, LentExtent),
        span: Span,
    ) -> Self {
        Self {
            place,
            kind,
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

    pub fn needs(&self, local: &TypedBinder) -> bool {
        self.extent != LentExtent::Referent && self.place.is_part_of(local)
    }

    pub fn ends_with(&self, local: &TypedBinder) -> bool {
        let is_read_through = self.extent == LentExtent::Capture && local.ty.is_reference();
        self.needs(local) && !is_read_through
    }

    pub fn is_exclusive(&self) -> bool {
        self.kind.is_exclusive()
    }

    pub fn root(&self) -> BindingId {
        self.place.root()
    }
}
