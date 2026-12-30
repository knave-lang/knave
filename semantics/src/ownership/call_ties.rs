use std::rc::Rc;

use super::emitted_signatures::KeptPart;
use super::kept_by_result::KeptByResult;
use crate::types::{PassedCall, TemplateTies, TypedExpr};

pub trait CallTies {
    fn of(&self, call: PassedCall<'_>) -> Option<TemplateTies>;

    fn kept_until_the_call<'e>(
        &'e self,
        call: PassedCall<'e>,
        position: usize,
    ) -> Option<KeptPart<'e>>;

    fn leave_out(&self, callee: &TypedExpr, position: usize) -> bool;

    fn references_declared(&self, callee: &TypedExpr, position: usize) -> usize;

    fn lends_a_written_mut_at_the_call(&self, callee: &TypedExpr, position: usize) -> bool;

    fn is_a_written_template(&self, callee: &TypedExpr) -> bool;

    fn emitted_order(&self, call: PassedCall<'_>) -> Vec<usize>;

    fn kept_by_the_result_of(&self, callee: &TypedExpr) -> KeptByResult;
}

impl<T: CallTies> CallTies for Rc<T> {
    fn of(&self, call: PassedCall<'_>) -> Option<TemplateTies> {
        self.as_ref().of(call)
    }

    fn kept_until_the_call<'e>(
        &'e self,
        call: PassedCall<'e>,
        position: usize,
    ) -> Option<KeptPart<'e>> {
        self.as_ref().kept_until_the_call(call, position)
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

    fn is_a_written_template(&self, callee: &TypedExpr) -> bool {
        self.as_ref().is_a_written_template(callee)
    }

    fn emitted_order(&self, call: PassedCall<'_>) -> Vec<usize> {
        self.as_ref().emitted_order(call)
    }

    fn kept_by_the_result_of(&self, callee: &TypedExpr) -> KeptByResult {
        self.as_ref().kept_by_the_result_of(callee)
    }
}
