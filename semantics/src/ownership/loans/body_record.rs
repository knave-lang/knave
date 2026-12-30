use super::closure::Closure;
use super::holdings::Holdings;
use super::loan_id::LoanId;
use super::loan_table::LoanTable;
use super::locals::{LastingValues, RecordedDefinitions};
use super::outlived_binder::OutlivedBinder;
use super::pending::PendingOperands;
use super::value_regions::ValueRegions;
use crate::core::BindingId;

#[derive(Default)]
pub struct BodyRecord<'w> {
    pub loans: LoanTable,
    pub regions: ValueRegions,
    pub definitions: RecordedDefinitions,
    pub restored: Vec<(BindingId, LoanId)>,
    pub returned: Holdings,
    pub lasting: LastingValues,
    pub pending: PendingOperands,
    pub closures: Vec<Closure<'w>>,
    pub outlived: Vec<OutlivedBinder<'w>>,
}

impl BodyRecord<'_> {
    pub fn regions_without_replacements(&self) -> &ValueRegions {
        (self.lasting.regions_without_replacements.as_deref()).unwrap_or(&self.regions)
    }
}
