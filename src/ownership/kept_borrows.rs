use crate::types::{Type, TypedExpr};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CopiedReferences {
    LoseTheirLoans,
    KeepTheirLoans,
}

pub trait KeptBorrows {
    fn part_keeps_every_borrow(&self, part: &Type, whole: &Type) -> bool;

    fn copied_references(&self) -> CopiedReferences;

    fn references_share_a_lifetime_in(&self, result: &TypedExpr) -> bool;
}
