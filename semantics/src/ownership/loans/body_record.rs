use super::closure::Closure;
use super::holders::{GivenHoldings, ReplacedLocals};
use super::holdings::Holdings;
use super::loan_id::LoanId;
use super::loan_table::LoanTable;
use super::outlived_binder::OutlivedBinder;
use super::value_regions::ValueRegions;
use crate::core::BindingId;

#[derive(Default)]
pub struct BodyRecord<'w> {
    pub loans: LoanTable,
    pub regions: ValueRegions,
    pub given: Vec<GivenHoldings>,
    pub restored: Vec<(BindingId, LoanId)>,
    pub returned: Holdings,
    pub replaced: ReplacedLocals,
    pub closures: Vec<Closure<'w>>,
    pub outlived: Vec<OutlivedBinder<'w>>,
}
