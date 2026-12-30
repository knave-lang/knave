use rustc_hash::FxHashMap;

use crate::core::BindingId;
use crate::expand::budget_arena::BudgetId;

#[derive(Default)]
pub(super) struct Definers {
    budgets: FxHashMap<BindingId, Vec<BudgetId>>,
}

impl Definers {
    pub(super) fn add(&mut self, binding: BindingId, definer: BudgetId) {
        self.budgets.entry(binding).or_default().push(definer);
    }

    pub(super) fn of(&self, binding: BindingId) -> impl Iterator<Item = BudgetId> {
        self.budgets.get(&binding).into_iter().flatten().copied()
    }

    pub(super) fn defined(&self) -> impl Iterator<Item = BindingId> {
        self.budgets.keys().copied()
    }
}
