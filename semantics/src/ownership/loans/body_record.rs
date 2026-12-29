use super::closure::Closure;
use super::holdings::Holdings;
use super::loan_id::LoanId;
use super::loan_table::LoanTable;
use super::outlived_binder::OutlivedBinder;
use super::value_events::ValueEvents;
use super::value_regions::ValueRegions;
use crate::core::BindingId;

#[derive(Default)]
pub struct BodyRecord<'w> {
    pub loans: LoanTable,
    pub regions: ValueRegions,
    pub restored: Vec<(BindingId, LoanId)>,
    pub events: ValueEvents,
    pub regions_at_drops: Option<ValueRegions>,
    pub returned: Holdings,
    pub closures: Vec<Closure<'w>>,
    pub outlived: Vec<OutlivedBinder<'w>>,
}
