use std::rc::Rc;

use super::kept_by_result::KeptByResult;
use crate::types::{PassedCall, TemplateTies, TypedExpr};

pub trait CallTies {
    fn of(&self, call: PassedCall<'_>) -> Option<TemplateTies>;

    fn leave_out(&self, callee: &TypedExpr, position: usize) -> bool;

    fn kept_by_the_result_of(&self, callee: &TypedExpr) -> KeptByResult;
}

impl<T: CallTies> CallTies for Rc<T> {
    fn of(&self, call: PassedCall<'_>) -> Option<TemplateTies> {
        self.as_ref().of(call)
    }

    fn leave_out(&self, callee: &TypedExpr, position: usize) -> bool {
        self.as_ref().leave_out(callee, position)
    }

    fn kept_by_the_result_of(&self, callee: &TypedExpr) -> KeptByResult {
        self.as_ref().kept_by_the_result_of(callee)
    }
}
