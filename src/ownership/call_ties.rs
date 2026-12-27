use super::kept_by_result::KeptByResult;
use crate::types::{PassedCall, TemplateTies, TypedExpr};

pub trait CallTies {
    fn of(&self, call: PassedCall<'_>) -> Option<TemplateTies>;

    fn lent_with_their_content(&self, call: PassedCall<'_>) -> Vec<usize>;

    fn kept_by_the_result_of(&self, callee: &TypedExpr) -> KeptByResult;
}
