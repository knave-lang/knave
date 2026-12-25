use std::collections::BTreeSet;

use super::loan_id::LoanId;
use super::value_regions::ValueRegions;
use super::value_write::ValueWrite;
use crate::core::BindingId;

#[derive(Default)]
pub struct ValueFlow {
    regions: ValueRegions,
    writes: Vec<ValueWrite>,
    replaced: BTreeSet<BindingId>,
}

impl ValueFlow {
    pub fn define(&mut self, write: ValueWrite) {
        self.regions.flow_into(write.binding, &write.held);
        self.record(write);
    }

    pub fn replace(&mut self, write: ValueWrite) {
        self.replaced.insert(write.binding);
        self.record(write);
    }

    pub fn resolved(self) -> Self {
        Self {
            regions: self.regions.resolved(),
            ..self
        }
    }

    pub fn regions(&self) -> &ValueRegions {
        &self.regions
    }

    pub fn writes(&self) -> &[ValueWrite] {
        &self.writes
    }

    pub fn loans_of_replaced_values(&self) -> BTreeSet<LoanId> {
        if self.replaced.is_empty() {
            return BTreeSet::new();
        }
        self.regions
            .held()
            .filter(|(value, _)| self.replaced.contains(value))
            .map(|(_, loan)| loan)
            .collect()
    }

    fn record(&mut self, write: ValueWrite) {
        if write.holds_a_loan() {
            self.writes.push(write);
        }
    }
}
