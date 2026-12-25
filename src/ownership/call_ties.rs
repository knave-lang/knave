use super::kept_by_result::KeptByResult;
use crate::types::{PassedCall, TemplateTies, TypedExpr};

pub trait CallTies {
    fn of(&self, call: PassedCall<'_>) -> Option<TemplateTies>;

    fn kept_by_the_result_of(&self, callee: &TypedExpr) -> KeptByResult;

    fn makes_an_opaque_closure(&self, callee: &TypedExpr) -> bool;
}
