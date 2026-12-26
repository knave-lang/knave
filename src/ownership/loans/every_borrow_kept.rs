use crate::ownership::kept_borrows::KeptBorrows;
use crate::types::{Type, TypedExpr};

pub struct EveryBorrowKept;

impl KeptBorrows for EveryBorrowKept {
    fn part_keeps_every_borrow(&self, _part: &Type, _whole: &Type) -> bool {
        true
    }

    fn layers_coerced_away(&self, _read: &TypedExpr) -> usize {
        0
    }
}
