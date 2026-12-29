use super::borrow_holding_types::BorrowHoldingTypes;
use super::kept_reads::KeptReads;
use super::value_detail::ValueDetail;
use crate::ownership::call_ties::CallTies;

pub struct LoanPremises<'p> {
    pub values: Box<dyn ValueDetail + 'p>,
    pub ties: Box<dyn CallTies + 'p>,
    pub kept: KeptReads<'p>,
    pub borrow_holding: BorrowHoldingTypes<'p>,
}
