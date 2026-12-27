use std::rc::Rc;

use crate::ownership::call_ties::CallTies;
use crate::ownership::kept_by_result::KeptByResult;
use crate::ownership::loan_slots::{FlowSource, PassedFunctions, SlotLinks, SlotMove};
use crate::ownership::result_ties::ResultTies;
use crate::types::{PassedCall, TemplateTies, TypedExpr};

pub struct UndividedTies<'p> {
    ties: Rc<ResultTies<'p>>,
}

impl<'p> From<Rc<ResultTies<'p>>> for UndividedTies<'p> {
    fn from(ties: Rc<ResultTies<'p>>) -> Self {
        Self { ties }
    }
}

impl CallTies for UndividedTies<'_> {
    fn of(&self, call: PassedCall<'_>) -> Option<TemplateTies> {
        self.ties.of(call)
    }

    fn links(&self, callee: &TypedExpr, position: usize) -> Rc<SlotLinks> {
        if self.ties.function_ties_only_part_of(callee, position) {
            self.ties.links(callee, position)
        } else {
            Rc::new(SlotMove::STAY.into())
        }
    }

    fn links_through(
        &self,
        callee: &TypedExpr,
        source: FlowSource,
        passed: &PassedFunctions,
    ) -> SlotLinks {
        match source {
            FlowSource::Argument(position)
                if self.ties.function_ties_only_part_of(callee, position) =>
            {
                self.ties.links_through(callee, source, passed)
            }
            _ => SlotMove::STAY.into(),
        }
    }

    fn leave_out(&self, callee: &TypedExpr, position: usize) -> bool {
        self.ties.leave_out(callee, position)
    }

    fn kept_by_the_result_of(&self, callee: &TypedExpr) -> KeptByResult {
        self.ties.kept_by_the_result_of(callee)
    }
}
