use super::holdings::Holdings;
use super::lending::Lending;
use super::loan_kind::LoanKind;
use super::loan_place::LoanPlace;
use super::place_holdings::PlaceHoldings;
use crate::core::ReferenceKind;
use crate::types::{Type, TypedExpr};

pub struct WrittenBorrow<'w> {
    ty: &'w Type,
    place: &'w TypedExpr,
}

impl<'w> WrittenBorrow<'w> {
    pub fn new(ty: &'w Type, place: &'w TypedExpr) -> Self {
        Self { ty, place }
    }

    pub fn holdings(&self, held: PlaceHoldings) -> Holdings {
        if self.place.ty == *self.ty {
            held.reference()
        } else {
            held.borrowed()
        }
    }

    pub fn lending(&self, kind: ReferenceKind) -> Option<Lending> {
        LoanPlace::of(self.place)
            .map(|place| Lending::new(place, <dyn LoanKind>::of(kind), self.place.span))
    }
}
