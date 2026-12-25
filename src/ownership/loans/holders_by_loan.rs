use std::collections::BTreeSet;

use rustc_hash::FxHashMap;

use super::held_loan::HeldLoan;
use super::loan_id::LoanId;
use super::value_regions::ValueRegions;
use crate::core::BindingId;

pub struct HoldersByLoan {
    holders: FxHashMap<LoanId, BTreeSet<(BindingId, HeldLoan)>>,
}

impl HoldersByLoan {
    pub fn of(regions: &ValueRegions) -> Self {
        let mut holders: FxHashMap<LoanId, BTreeSet<(BindingId, HeldLoan)>> = FxHashMap::default();
        for (value, held) in regions.held() {
            let holding = holders.entry(held.loan).or_default();
            holding.insert((value, held));
        }
        Self { holders }
    }

    pub fn holding_values(&self) -> impl Iterator<Item = BindingId> + '_ {
        (self.holders.values().flatten()).map(|(value, _)| *value)
    }

    pub fn holders(&self, loan: LoanId) -> impl Iterator<Item = (BindingId, HeldLoan)> + '_ {
        self.holders.get(&loan).into_iter().flatten().copied()
    }
}
