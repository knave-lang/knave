use super::holdings::Holdings;
use super::loan_table::LoanTable;
use super::outlived_loans::OutlivedLoans;
use super::point_graph::PointGraph;
use super::value_regions::ValueRegions;
use super::walked_body::WalkedBody;

pub struct BodyRecord<'w> {
    pub graph: PointGraph,
    pub loans: LoanTable,
    pub regions: ValueRegions,
    pub returned: Holdings,
    pub body: WalkedBody<'w>,
    pub outlived: OutlivedLoans,
}
