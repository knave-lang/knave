use super::kept_by_result::KeptByResult;
use super::unproven_flows::UnprovenFlows;
use crate::types::{PassedCall, TemplateTies, TypedExpr};

pub trait CallTies {
    fn of(&self, call: PassedCall<'_>) -> Option<TemplateTies>;

    fn kept_by_the_result_of(&self, callee: &TypedExpr) -> KeptByResult;

    fn unproven_flows(&self) -> Option<&UnprovenFlows<'_>> {
        None
    }
}
