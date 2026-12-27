use std::collections::BTreeSet;

use super::holders_by_loan::HoldersByLoan;
use super::loan_id::LoanId;
use super::loan_table::LoanTable;
use super::point_graph::PointGraph;

pub struct LoansBesideClosures<'b> {
    pub graph: &'b PointGraph,
    pub loans: &'b LoanTable,
    pub holders: HoldersByLoan,
    pub returned: BTreeSet<LoanId>,
}
