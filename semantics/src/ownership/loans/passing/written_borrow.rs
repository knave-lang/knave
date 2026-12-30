use crate::core::ReferenceKind;
use crate::ownership::loans::holdings::Holdings;
use crate::ownership::loans::lender::Lender;
use crate::ownership::loans::lending::Lending;
use crate::ownership::loans::loan_kind::LoanKind;
use crate::ownership::loans::loan_place::LoanPlace;
use crate::ownership::loans::place_holdings::PlaceHoldings;
use crate::types::{ChangedRoot, Type, TypedExpr};

pub struct WrittenBorrow<'w> {
    kind: ReferenceKind,
    ty: &'w Type,
    place: &'w TypedExpr,
}

impl<'w> WrittenBorrow<'w> {
    pub fn new((kind, ty): (ReferenceKind, &'w Type), place: &'w TypedExpr) -> Self {
        Self { kind, ty, place }
    }

    pub fn as_mut(value: &'w TypedExpr) -> Option<Self> {
        ChangedRoot::written_loan(value)
            .map(|place| Self::new((ReferenceKind::Mutable, &value.ty), place))
    }

    pub fn place(&self) -> &'w TypedExpr {
        self.place
    }

    pub fn lent(&self, held: PlaceHoldings, lender: &mut Lender<'_>) -> Holdings {
        let lent = (self.lending()).map_or_else(Holdings::default, |lending| lender.lend(lending));
        self.holdings(held).merged(lent)
    }

    pub fn holdings(&self, held: PlaceHoldings) -> Holdings {
        if self.place.ty == *self.ty {
            held.reference()
        } else {
            held.borrowed()
        }
    }

    pub fn lending(&self) -> Option<Lending> {
        LoanPlace::of(self.place)
            .map(|place| Lending::new(place, <dyn LoanKind>::of(self.kind), self.place.span))
    }
}
