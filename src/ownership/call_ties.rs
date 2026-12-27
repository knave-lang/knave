use super::kept_by_result::KeptByResult;
use crate::types::{ClosureHolders, PassedCall, TemplateTies, TypedExpr};

pub trait CallTies {
    fn of(&self, call: PassedCall<'_>) -> Option<TemplateTies>;

    fn kept_by_the_result_of(&self, callee: &TypedExpr) -> KeptByResult;

    fn closure_holders(&self) -> ClosureHolders {
        ClosureHolders::KnownToHold
    }
}
