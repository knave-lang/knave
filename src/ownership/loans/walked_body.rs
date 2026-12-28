use super::closure::Closure;
use super::holdings::Holdings;
use super::loan_table::LoanTable;
use super::point_graph::PointGraph;
use super::scope_ending::ScopeEnding;
use super::value_regions::ValueRegions;

pub struct WalkedBody<'w> {
    pub graph: PointGraph,
    pub loans: LoanTable,
    pub regions: ValueRegions,
    pub returned: Holdings,
    pub closures: Vec<Closure<'w>>,
    pub endings: Vec<ScopeEnding<'w>>,
}
