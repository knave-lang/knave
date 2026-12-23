use super::loan_place::{LoanPlace, RootTie};
use super::stored_parts::StoredParts;
use crate::core::ReferenceKind;
use crate::types::{Type, TypedExpr};

pub struct WrittenBorrow<'w> {
    kind: ReferenceKind,
    lent: &'w TypedExpr,
}

impl<'w> WrittenBorrow<'w> {
    pub fn new(kind: ReferenceKind, lent: &'w TypedExpr) -> Self {
        Self { kind, lent }
    }

    pub fn place(&self, parts: &StoredParts<'_>) -> Option<LoanPlace> {
        let place = parts.place_of(self.lent)?;
        Some(if self.reborrows() {
            place.tied(RootTie::Outlives)
        } else {
            place
        })
    }

    fn reborrows(&self) -> bool {
        self.kind == ReferenceKind::Mutable && matches!(self.lent.ty, Type::Mut(..))
    }
}
