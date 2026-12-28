use super::control_flow_graph::ControlFlowGraph;
use super::loan_table::LoanTable;
use super::receipts::Receipts;

pub struct BodyRecords<'b> {
    pub graph: &'b mut ControlFlowGraph,
    pub loans: &'b mut LoanTable,
    pub receipts: &'b mut Receipts,
}
