use rustc_hash::FxHashSet;

use super::holdings::Holdings;
use super::loan_id::LoanId;
use super::region_reach::RegionReach;
use super::value_regions::ValueRegions;
use crate::core::BindingId;

#[derive(Default)]
pub struct ScopedRegions {
    regions: ValueRegions,
    ended: FxHashSet<BindingId>,
}

impl ScopedRegions {
    pub fn flow_into(&mut self, binding: BindingId, held: &Holdings) {
        self.regions.flow_into(binding, held);
    }

    pub fn end(&mut self, binding: BindingId) {
        self.ended.insert(binding);
    }

    pub fn has_ended(&self, binding: BindingId) -> bool {
        self.ended.contains(&binding)
    }

    pub fn loans_of_ended(&self, held: &Holdings) -> Vec<LoanId> {
        (held.values())
            .filter(|value| self.has_ended(value.binding()))
            .flat_map(|value| self.loans_of(&Holdings::from(value)))
            .collect()
    }

    pub fn loans_of(&self, held: &Holdings) -> Vec<LoanId> {
        RegionReach::new(&self.regions).loans_of(held)
    }

    pub fn into_regions(self) -> ValueRegions {
        self.regions
    }
}
