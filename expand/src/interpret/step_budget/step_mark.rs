use super::StepBudget;
use crate::source::Span;

pub struct StepMark {
    limit: u64,
    spent: u64,
    first_passed_at: Option<Span>,
}

impl StepMark {
    pub fn of(budget: &StepBudget) -> Self {
        Self {
            limit: budget.counts.limit.get(),
            spent: budget.counts.spent.get(),
            first_passed_at: budget.counts.first_passed_at.get(),
        }
    }

    pub fn restore(self, budget: &StepBudget) {
        budget.counts.limit.set(self.limit);
        budget.counts.spent.set(self.spent);
        budget.counts.first_passed_at.set(self.first_passed_at);
    }
}

#[cfg(test)]
mod tests {
    use super::StepMark;
    use crate::interpret::StepBudget;
    use crate::source::{SourceId, Span};

    #[test]
    fn restoring_gives_back_the_spent_steps() {
        let budget = StepBudget::of(1);
        let mark = StepMark::of(&budget);
        budget.spend().expect("one step fits");
        mark.restore(&budget);
        assert!(budget.spend().is_ok());
        assert!(budget.spend().is_err());
    }

    #[test]
    fn restoring_gives_back_the_limit() {
        let budget = StepBudget::of(1);
        let mark = StepMark::of(&budget);
        budget.set_limit(5);
        mark.restore(&budget);
        assert_eq!(budget.limit(), 1);
    }

    #[test]
    fn restoring_forgets_the_call_that_passed_the_limit() {
        let budget = StepBudget::of(0);
        let mark = StepMark::of(&budget);
        budget.first_passed_at(Span::new(SourceId::new(0), 0..1));
        mark.restore(&budget);
        let later = Span::new(SourceId::new(0), 2..3);
        assert_eq!(budget.first_passed_at(later), later);
    }
}
