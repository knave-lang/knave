use crate::types::{Type, TypedExpr};

pub trait KeptBorrows {
    fn part_keeps_every_borrow(&self, part: &Type, whole: &Type) -> bool;

    fn layers_coerced_away(&self, read: &TypedExpr) -> usize;

    fn tells_apart_the_parts_read_by(&self, _read: &TypedExpr) -> bool {
        true
    }
}
