use rustc_hash::FxHashSet;

use super::closure::Closure;
use super::holdings::Holdings;
use super::loan_table::LoanTable;
use super::locals::RecordedDefinitions;
use super::pending::PendingOperands;
use super::scope::RestoredLoans;
use super::scopes::recorded_scopes::RecordedScopes;
use super::value_regions::ValueRegions;
use crate::core::BindingId;

#[derive(Default)]
pub struct BodyRecord<'w> {
    pub loans: LoanTable,
    pub regions: ValueRegions,
    pub regions_without_replacements: Option<Box<ValueRegions>>,
    pub definitions: RecordedDefinitions,
    pub restored: RestoredLoans,
    pub returned: Holdings,
    pub unseen_holders: FxHashSet<BindingId>,
    pub pending: PendingOperands,
    pub closures: Vec<Closure<'w>>,
    pub scopes: RecordedScopes<'w>,
}

impl BodyRecord<'_> {
    pub fn regions_without_replacements(&self) -> &ValueRegions {
        (self.regions_without_replacements.as_deref()).unwrap_or(&self.regions)
    }
}
