use super::kept_by_result::KeptByResult;
use crate::types::{ClosureHolders, PassedCall, TemplateTies, Type, TypedExpr};

pub trait CallTies {
    fn of(&self, call: PassedCall<'_>) -> Option<TemplateTies>;

    fn kept_by_the_result_of(&self, callee: &TypedExpr) -> KeptByResult;

    fn closure_holders(&self) -> ClosureHolders {
        ClosureHolders::KnownToHold
    }

    fn leaves_temporaries(&self, _callee: &TypedExpr) -> bool {
        false
    }

    fn may_hide_a_borrow(&self, _ty: &Type) -> bool {
        false
    }
}
