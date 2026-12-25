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

    fn kept_by_the_result_of(&self, callee: &TypedExpr) -> KeptByResult;
}
