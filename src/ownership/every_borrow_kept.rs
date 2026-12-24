use super::kept_borrows::KeptBorrows;
use crate::types::{Type, TypedExpr};

pub struct EveryBorrowKept;

impl KeptBorrows for EveryBorrowKept {
    fn part_keeps_every_borrow(&self, _part: &Type, _whole: &Type) -> bool {
        true
    }

    fn result_before_coercion<'e>(&self, callee: &'e TypedExpr) -> Option<&'e Type> {
        match &callee.ty {
            Type::Function(_, _, result) => Some(result),
            _ => None,
        }
    }
}
