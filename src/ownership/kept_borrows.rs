use crate::types::{Type, TypedExpr};

pub trait KeptBorrows {
    fn part_keeps_every_borrow(&self, part: &Type, whole: &Type) -> bool;

    fn layers_coerced_away(&self, read: &TypedExpr) -> usize;

    fn parts_are_told_apart(&self) -> bool {
        true
    }
}
