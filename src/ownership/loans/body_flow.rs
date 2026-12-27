use super::control_flow_graph::ControlFlowGraph;
use super::loan_table::LoanTable;
use super::scoped_regions::ScopedRegions;

#[derive(Default)]
pub struct BodyFlow {
    pub graph: ControlFlowGraph,
    pub loans: LoanTable,
    pub regions: ScopedRegions,
}
