use std::rc::Rc;

use super::kept_by_result::KeptByResult;
use crate::types::{PassedCall, TemplateTies, TypedExpr};

pub trait CallTies {
    fn of(&self, call: PassedCall<'_>) -> Option<TemplateTies>;

    fn leave_out(&self, callee: &TypedExpr, position: usize) -> bool;

    fn references_declared(&self, callee: &TypedExpr, position: usize) -> usize;

    fn lends_a_written_mut_at_the_call(&self, callee: &TypedExpr, position: usize) -> bool;

    fn takes_a_copy(&self, callee: &TypedExpr, position: usize) -> bool;

    fn emitted_order(&self, call: PassedCall<'_>) -> Vec<usize>;

    fn kept_by_the_result_of(&self, callee: &TypedExpr) -> KeptByResult;
}

impl<T: CallTies> CallTies for Rc<T> {
    fn of(&self, call: PassedCall<'_>) -> Option<TemplateTies> {
        self.as_ref().of(call)
    }

    fn leave_out(&self, callee: &TypedExpr, position: usize) -> bool {
        self.as_ref().leave_out(callee, position)
    }

    fn references_declared(&self, callee: &TypedExpr, position: usize) -> usize {
        self.as_ref().references_declared(callee, position)
    }

    fn lends_a_written_mut_at_the_call(&self, callee: &TypedExpr, position: usize) -> bool {
        (self.as_ref()).lends_a_written_mut_at_the_call(callee, position)
    }

    fn takes_a_copy(&self, callee: &TypedExpr, position: usize) -> bool {
        self.as_ref().takes_a_copy(callee, position)
    }

    fn emitted_order(&self, call: PassedCall<'_>) -> Vec<usize> {
        self.as_ref().emitted_order(call)
    }

    fn kept_by_the_result_of(&self, callee: &TypedExpr) -> KeptByResult {
        self.as_ref().kept_by_the_result_of(callee)
    }
}
