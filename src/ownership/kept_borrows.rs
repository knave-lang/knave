use crate::types::{Type, TypedExpr};

pub trait KeptBorrows {
    fn part_keeps_every_borrow(&self, part: &Type, whole: &Type) -> bool;

    fn references_share_a_lifetime_in(&self, result: &TypedExpr) -> bool;
}
