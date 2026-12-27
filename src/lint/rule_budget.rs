use crate::diagnostic::{Diagnostic, DiagnosticCode};
use crate::interpret::StepBudget;

pub struct RuleBudget;

impl RuleBudget {
    pub fn of(step_limit: u64) -> StepBudget {
        let budget = StepBudget::full();
        budget.set_limit(step_limit);
        budget
    }

    pub fn is_passed_by(failure: &Diagnostic) -> bool {
        failure.code() == Some(&DiagnosticCode::MACRO_STEP_LIMIT)
    }
}
