use super::kept_by_result::KeptByResult;
use super::signatures::ResultClosures;
use crate::types::{PassedCall, TemplateTies, TypedExpr};

pub trait CallTies {
    fn of(&self, call: PassedCall<'_>) -> Option<TemplateTies>;

    fn kept_by_the_result_of(&self, callee: &TypedExpr) -> KeptByResult;

    fn closures_in_the_result_of(&self, callee: &TypedExpr) -> ResultClosures;
}
