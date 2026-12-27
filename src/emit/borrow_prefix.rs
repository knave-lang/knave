use crate::core::ReferenceKind;
use crate::types::{Type, TypedExpr};

pub(super) struct BorrowPrefix;

impl BorrowPrefix {
    pub(super) fn of(kind: ReferenceKind, place: &TypedExpr, borrowed: &Type) -> &'static str {
        match kind {
            ReferenceKind::Shared if Self::borrows_the_referent(place, borrowed) => "&*",
            ReferenceKind::Shared => "&",
            ReferenceKind::Mutable => "&mut ",
        }
    }

    fn borrows_the_referent(place: &TypedExpr, borrowed: &Type) -> bool {
        matches!(place.ty, Type::Mut(..)) && !matches!(borrowed.referent(), Type::Mut(..))
    }
}
