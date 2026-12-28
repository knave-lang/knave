use super::FormBudget;

pub struct AllowanceMark {
    remaining: usize,
    step_limit: u64,
}

impl AllowanceMark {
    pub fn of(budget: &FormBudget) -> Self {
        Self {
            remaining: budget.remaining,
            step_limit: budget.steps.limit(),
        }
    }

    pub fn restore(self, budget: &mut FormBudget) {
        budget.remaining = self.remaining;
        budget.steps.set_limit(self.step_limit);
    }
}

#[cfg(test)]
mod tests {
    use super::{AllowanceMark, FormBudget};

    #[test]
    fn a_restored_allowance_keeps_the_spent_steps() {
        let mut budget = FormBudget::full();
        budget.steps().set_limit(1);
        let allowance = AllowanceMark::of(&budget);
        budget.steps().spend().expect("one step fits");
        budget.exhaust();
        allowance.restore(&mut budget);
        assert!(!budget.is_exhausted());
        assert!(budget.steps().spend().is_err());
    }

    #[test]
    fn a_restored_allowance_gives_back_the_step_limit() {
        let mut budget = FormBudget::full();
        let limit = budget.steps().limit();
        let allowance = AllowanceMark::of(&budget);
        budget.steps().set_limit(1);
        allowance.restore(&mut budget);
        assert_eq!(budget.steps().limit(), limit);
    }
}
