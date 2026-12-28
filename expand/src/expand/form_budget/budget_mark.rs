use super::FormBudget;
use crate::interpret::StepMark;

pub struct BudgetMark {
    remaining: usize,
    steps: StepMark,
}

impl BudgetMark {
    pub fn of(budget: &FormBudget) -> Self {
        Self {
            remaining: budget.remaining,
            steps: StepMark::of(&budget.steps),
        }
    }

    pub fn restore(self, budget: &mut FormBudget) {
        budget.remaining = self.remaining;
        self.steps.restore(&budget.steps);
    }
}
