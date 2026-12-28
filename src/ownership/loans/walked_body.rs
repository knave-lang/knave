use super::body_exits::BodyExits;
use super::closure::Closure;
use super::loan_table::LoanTable;
use super::point_graph::PointGraph;
use super::receipts::Receipts;
use super::value_regions::ValueRegions;

pub struct WalkedBody<'w> {
    pub graph: PointGraph,
    pub loans: LoanTable,
    pub receipts: Receipts,
    pub regions: ValueRegions,
    pub exits: BodyExits<'w>,
    pub closures: Vec<Closure<'w>>,
}
