use crate::ownership::kept_borrows::KeptBorrows;
use crate::types::{Type, TypedExpr};

pub struct WholeValuesKept;

impl KeptBorrows for WholeValuesKept {
    fn part_keeps_every_borrow(&self, _part: &Type, _whole: &Type) -> bool {
        true
    }

    fn layers_coerced_away(&self, _read: &TypedExpr) -> usize {
        0
    }

    fn parts_are_told_apart(&self) -> bool {
        false
    }
}
