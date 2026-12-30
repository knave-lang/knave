use crate::types::{Type, TypedArgument, TypedBinder, TypedExpr};

pub trait KeptBorrows {
    fn part_keeps_every_borrow(&self, part: &Type, whole: &Type) -> bool;

    fn result_before_coercion<'e>(&self, callee: &'e TypedExpr) -> Option<&'e Type>;

    fn capture_keeps_a_borrow_of(&self, _local: &Type) -> bool {
        true
    }

    fn copied_capture_keeps_a_borrow_of(&self, _local: &Type) -> bool {
        true
    }

    fn written_borrow_keeps_the_loans_of(&self, _lent: &TypedExpr) -> bool {
        true
    }

    fn recur_reads(&self, _argument: &TypedArgument, _name: &TypedBinder) -> bool {
        true
    }
}
