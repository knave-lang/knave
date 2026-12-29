use rustc_hash::FxHashMap;

use super::loan_id::LoanId;
use super::loan_table::LoanTable;
use crate::core::BindingId;

pub struct LoansByRoot {
    lent_from: FxHashMap<BindingId, Vec<LoanId>>,
}

impl LoansByRoot {
    pub fn of(loans: &LoanTable) -> Self {
        let mut lent_from: FxHashMap<BindingId, Vec<LoanId>> = FxHashMap::default();
        for loan in loans.ids() {
            let root = loans.loan(loan).lending().lent().root();
            lent_from.entry(root).or_default().push(loan);
        }
        Self { lent_from }
    }

    pub fn lent_from(&self, root: BindingId) -> &[LoanId] {
        self.lent_from.get(&root).map_or(&[], Vec::as_slice)
    }
}
