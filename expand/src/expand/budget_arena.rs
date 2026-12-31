use super::form_budget::{BudgetMark, FormBudget};

#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize,
)]
pub struct BudgetId(usize);

pub struct BudgetArena {
    budgets: Vec<FormBudget>,
    spending: BudgetId,
}

pub struct ArenaMark {
    budgets: Vec<BudgetMark>,
}

impl BudgetArena {
    pub fn open(&mut self) -> BudgetId {
        let id = BudgetId(self.budgets.len());
        self.budgets.push(FormBudget::full());
        id
    }

    pub fn spending(&self) -> BudgetId {
        self.spending
    }

    pub fn spend_from(&mut self, budget: BudgetId) {
        self.spending = budget;
    }

    pub fn current(&self) -> &FormBudget {
        &self.budgets[self.spending.0]
    }

    pub fn current_mut(&mut self) -> &mut FormBudget {
        &mut self.budgets[self.spending.0]
    }

    pub fn mark(&self) -> ArenaMark {
        ArenaMark {
            budgets: self.budgets.iter().map(BudgetMark::of).collect(),
        }
    }

    pub fn roll_back(&mut self, mark: ArenaMark) {
        self.budgets.truncate(mark.budgets.len());
        for (budget, before) in self.budgets.iter_mut().zip(mark.budgets) {
            before.restore(budget);
        }
    }
}

impl Default for BudgetArena {
    fn default() -> Self {
        Self {
            budgets: vec![FormBudget::full()],
            spending: BudgetId(0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spends_from_the_budget_it_switched_to() {
        let mut arena = BudgetArena::default();
        let opened = arena.open();
        arena.spend_from(opened);
        assert_eq!(arena.spending(), opened);
    }

    #[test]
    fn keeps_each_opened_budget_apart() {
        let mut arena = BudgetArena::default();
        let exhausted = arena.open();
        let untouched = arena.open();
        arena.spend_from(exhausted);
        arena.current_mut().exhaust();
        arena.spend_from(untouched);
        assert!(!arena.current().is_exhausted());
        arena.spend_from(exhausted);
        assert!(arena.current().is_exhausted());
    }

    #[test]
    fn rolling_back_restores_a_budget_that_is_not_current() {
        let mut arena = BudgetArena::default();
        let pending = arena.open();
        let outer = arena.spending();
        let mark = arena.mark();
        arena.spend_from(pending);
        arena.current_mut().exhaust();
        arena.current().steps().set_limit(1);
        arena.current().steps().spend().expect("one step fits");
        arena.spend_from(outer);
        arena.roll_back(mark);
        arena.spend_from(pending);
        assert!(!arena.current().is_exhausted());
        assert!(arena.current().steps().spend_work(2).is_ok());
    }

    #[test]
    fn rolling_back_closes_the_budgets_opened_since_the_mark() {
        let mut arena = BudgetArena::default();
        let mark = arena.mark();
        let opened = arena.open();
        arena.roll_back(mark);
        assert_eq!(arena.open(), opened);
    }
}
