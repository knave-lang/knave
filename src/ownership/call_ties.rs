use std::rc::Rc;

use super::kept_by_result::KeptByResult;
use super::loan_slots::{FlowSource, PassedFunctions, SlotLinks};
use crate::types::{PassedCall, TemplateTies, TypedExpr};

pub trait CallTies {
    fn of(&self, call: PassedCall<'_>) -> Option<TemplateTies>;

    fn links(&self, callee: &TypedExpr, position: usize) -> Rc<SlotLinks>;

    fn links_through(
        &self,
        callee: &TypedExpr,
        source: FlowSource,
        passed: &PassedFunctions,
    ) -> SlotLinks;

    fn leave_out(&self, callee: &TypedExpr, position: usize) -> bool;

    fn kept_by_the_result_of(&self, callee: &TypedExpr) -> KeptByResult;
}

impl<T: CallTies> CallTies for Rc<T> {
    fn of(&self, call: PassedCall<'_>) -> Option<TemplateTies> {
        self.as_ref().of(call)
    }

    fn links(&self, callee: &TypedExpr, position: usize) -> Rc<SlotLinks> {
        self.as_ref().links(callee, position)
    }

    fn links_through(
        &self,
        callee: &TypedExpr,
        source: FlowSource,
        passed: &PassedFunctions,
    ) -> SlotLinks {
        self.as_ref().links_through(callee, source, passed)
    }

    fn leave_out(&self, callee: &TypedExpr, position: usize) -> bool {
        self.as_ref().leave_out(callee, position)
    }

    fn kept_by_the_result_of(&self, callee: &TypedExpr) -> KeptByResult {
        self.as_ref().kept_by_the_result_of(callee)
    }
}
