use rustc_hash::FxHashSet;

use super::loan::Loan;
use super::loan_rules::LoanRules;
use crate::core::BindingId;
use crate::types::TypedBinder;

pub struct StoringLocals {
    when_changed: FxHashSet<BindingId>,
    when_read: FxHashSet<BindingId>,
}

impl StoringLocals {
    pub fn among(binders: &[&TypedBinder], rules: &LoanRules<'_>) -> Self {
        let hiding: FxHashSet<BindingId> = (binders.iter())
            .filter(|binder| {
                rules
                    .borrow_holding_types()
                    .caution()
                    .may_hide_a_borrow(&binder.ty)
            })
            .map(|binder| binder.binding)
            .collect();
        let holding = (binders.iter())
            .filter(|binder| rules.borrow_holding_types().include(&binder.ty))
            .map(|binder| binder.binding);
        Self {
            when_changed: holding.chain(hiding.iter().copied()).collect(),
            when_read: hiding,
        }
    }

    pub fn may_store_through(&self, loan: &Loan) -> bool {
        let lender = loan.lending().lent().root();
        self.when_read.contains(&lender)
            || (loan.is_exclusive() && self.when_changed.contains(&lender))
    }
}
