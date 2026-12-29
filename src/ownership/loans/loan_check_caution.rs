use super::walk_caution::WalkCaution;
use crate::types::{ClosureHolders, Type, TypedExpr};

pub struct LoanCheckCaution;

impl WalkCaution for LoanCheckCaution {
    fn closure_holders(&self) -> ClosureHolders {
        ClosureHolders::KnownToHold
    }

    fn may_hide_a_borrow(&self, _ty: &Type) -> bool {
        false
    }

    fn may_leave_temporaries(&self, _callee: &TypedExpr) -> bool {
        false
    }

    fn lends_by_default(&self) -> bool {
        false
    }
}
