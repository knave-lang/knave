use super::body_flow::BodyFlow;
use super::holdings::Holdings;
use super::loan_table::LoanTable;
use super::point_id::PointId;
use super::received_loan::ReceivedLoan;
use crate::core::BindingId;
use crate::source::Span;

pub struct OperandEvaluation<'b> {
    flow: &'b mut BodyFlow,
}

impl<'b> OperandEvaluation<'b> {
    pub fn new(flow: &'b mut BodyFlow) -> Self {
        Self { flow }
    }

    pub fn loans(&self) -> &LoanTable {
        &self.flow.loans
    }

    pub fn next_point(&self) -> PointId {
        self.flow.graph.upcoming()
    }

    pub fn use_value(&mut self, point: PointId, value: BindingId, span: Span) {
        self.flow.graph.values().using(point, value, span);
    }

    pub fn keep_closures_since(&mut self, first: PointId, held: &Holdings) {
        if !self.flow.loans.lends_a_capture() {
            return;
        }
        let ended = self.flow.regions.loans_of_ended(held);
        if held.captures().is_empty() && ended.is_empty() {
            return;
        }
        for point in first.until(self.next_point()) {
            let graph = &mut self.flow.graph;
            graph.receive(point, held.captures().loans().map(ReceivedLoan::Enclosed));
            graph.receive(point, ended.iter().copied().map(ReceivedLoan::Enclosed));
        }
    }
}
