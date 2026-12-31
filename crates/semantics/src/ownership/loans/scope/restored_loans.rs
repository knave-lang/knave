use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::ownership::loans::loan_id::LoanId;

#[derive(Default)]
pub struct RestoredLoans {
    held: Vec<(BindingId, LoanId)>,
    lenders: FxHashSet<BindingId>,
}

impl RestoredLoans {
    pub fn new(
        held: impl Iterator<Item = (BindingId, LoanId)>,
        lenders: FxHashSet<BindingId>,
    ) -> Self {
        Self {
            held: held.collect(),
            lenders,
        }
    }

    pub fn held(&self) -> impl Iterator<Item = (BindingId, LoanId)> + '_ {
        self.held.iter().copied()
    }

    pub fn lenders(&self) -> &FxHashSet<BindingId> {
        &self.lenders
    }
}
