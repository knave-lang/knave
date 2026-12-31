use super::loans::ClaimedMuts;
use crate::types::{Type, TypedExpr};

pub trait KeptBorrows {
    fn part_keeps_every_borrow(&self, part: &Type, whole: &Type) -> bool;

    fn result_before_coercion<'e>(&self, callee: &'e TypedExpr) -> Option<&'e Type>;

    fn value_keeps_the_borrows_of(&self, _source: &Type, _value: &Type) -> bool {
        true
    }

    fn capture_keeps_a_borrow_of(&self, _local: &Type) -> bool {
        true
    }

    fn copied_capture_keeps_a_borrow_of(&self, _local: &Type) -> bool {
        true
    }

    fn muts_claimed_before_later_operands(&self, _callee: &TypedExpr) -> ClaimedMuts {
        ClaimedMuts::Written
    }

    fn a_replacement_reads_the_old_value(&self) -> bool {
        true
    }
}
