use std::collections::BTreeSet;

use rustc_hash::FxHashMap;

use super::loan_id::LoanId;
use super::loan_table::LoanTable;
use super::value_regions::ValueRegions;
use crate::core::BindingId;

#[derive(Default)]
pub struct LoanIndex {
    lent_from: FxHashMap<BindingId, Vec<LoanId>>,
    holders: FxHashMap<LoanId, BTreeSet<BindingId>>,
}

impl LoanIndex {
    pub fn of(loans: &LoanTable, regions: &ValueRegions) -> Self {
        let mut index = Self::default();
        for (loan, root) in loans.lent_roots() {
            index.lent_from.entry(root).or_default().push(loan);
        }
        for (value, loan) in regions.held() {
            index.holders.entry(loan).or_default().insert(value);
        }
        index
    }

    pub fn lent_from(&self, root: BindingId) -> &[LoanId] {
        self.lent_from.get(&root).map_or(&[], Vec::as_slice)
    }

    pub fn holding_values(&self) -> impl Iterator<Item = BindingId> + '_ {
        self.holders.values().flatten().copied()
    }

    pub fn holders(&self, loan: LoanId) -> impl Iterator<Item = BindingId> + '_ {
        self.holders.get(&loan).into_iter().flatten().copied()
    }
}
