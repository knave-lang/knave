use crate::core::ReferenceKind;
use crate::ownership::loans::holdings::Holdings;
use crate::ownership::loans::lending::Lending;
use crate::ownership::loans::loan_kind::LoanKind;
use crate::ownership::loans::loan_place::LoanPlace;
use crate::ownership::loans::place_holdings::PlaceHoldings;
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
