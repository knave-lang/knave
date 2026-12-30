use std::collections::BTreeSet;

use rustc_hash::FxHashMap;

use super::loan_id::LoanId;
use crate::core::BindingId;

#[derive(Default)]
pub struct HoldersByLoan {
    holders: FxHashMap<LoanId, BTreeSet<BindingId>>,
}

impl HoldersByLoan {
    pub fn of(held: impl IntoIterator<Item = (BindingId, LoanId)>) -> Self {
        let mut holders: FxHashMap<LoanId, BTreeSet<BindingId>> = FxHashMap::default();
        for (value, loan) in held {
            holders.entry(loan).or_default().insert(value);
        }
        Self { holders }
    }

    pub fn holding_values(&self) -> impl Iterator<Item = BindingId> + '_ {
        self.holders.values().flatten().copied()
    }

    pub fn holders(&self, loan: LoanId) -> impl Iterator<Item = BindingId> + '_ {
        self.holders.get(&loan).into_iter().flatten().copied()
    }
}
