use crate::types::{Type, TypedExpr};

pub trait KeptBorrows {
    fn part_keeps_every_borrow(&self, part: &Type, whole: &Type) -> bool;

    fn result_before_coercion<'e>(&self, callee: &'e TypedExpr) -> Option<&'e Type>;
}
