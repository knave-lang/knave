use crate::ownership::kept_borrows::{CopiedReferences, KeptBorrows};
use crate::types::{Type, TypedExpr};

pub struct EveryBorrowKept;

impl KeptBorrows for EveryBorrowKept {
    fn part_keeps_every_borrow(&self, _part: &Type, _whole: &Type) -> bool {
        true
    }

    fn copied_references(&self) -> CopiedReferences {
        CopiedReferences::KeepTheirLoans
    }

    fn references_share_a_lifetime_in(&self, _result: &TypedExpr) -> bool {
        true
    }
}
