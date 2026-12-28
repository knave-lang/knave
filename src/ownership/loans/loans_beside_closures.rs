use std::collections::BTreeSet;

use super::holders_by_loan::HoldersByLoan;
use super::loan_id::LoanId;
use super::loan_table::LoanTable;
use super::point_graph::PointGraph;
use super::receiving_call::ReceivingCall;
use super::temporary::Temporary;

pub struct LoansBesideClosures<'b> {
    pub graph: &'b PointGraph,
    pub loans: &'b LoanTable,
    pub calls: Vec<(&'b ReceivingCall, BTreeSet<LoanId>)>,
    pub temporaries: Vec<(&'b Temporary, BTreeSet<LoanId>)>,
    pub holders: HoldersByLoan,
    pub returned: BTreeSet<LoanId>,
}
