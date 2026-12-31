use crate::types::{Type, TypedExpr};

pub trait KeptBorrows {
    fn part_keeps_every_borrow(&self, part: &Type, whole: &Type) -> bool;

    fn result_before_coercion<'e>(&self, callee: &'e TypedExpr) -> Option<&'e Type>;

    fn capture_keeps_a_borrow_of(&self, _local: &Type) -> bool {
        true
    }

    fn copied_capture_keeps_a_borrow_of(&self, _local: &Type) -> bool {
        true
    }

    fn operands_are_read_before_the_change_of(&self, _callee: &TypedExpr) -> bool {
        false
    }

    fn a_replacement_reads_the_old_value(&self) -> bool {
        true
    }
}
