use super::control_flow_graph::ControlFlowGraph;
use super::holdings::Holdings;
use super::loan_table::LoanTable;
use super::value_events::ValueEvents;

#[derive(Default)]
pub struct BodyRecords {
    pub graph: ControlFlowGraph,
    pub loans: LoanTable,
    pub events: ValueEvents,
    pub read_by_destructors: Holdings,
}

impl BodyRecords {
    pub fn read_by_a_destructor(&mut self, held: &Holdings) {
        self.read_by_destructors =
            std::mem::take(&mut self.read_by_destructors).merged(held.clone());
    }
}
