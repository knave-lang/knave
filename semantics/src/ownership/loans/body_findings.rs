use rustc_hash::FxHashSet;

use super::loan_problems::LoanProblem;
use crate::core::BindingId;

#[derive(Default)]
pub struct BodyFindings {
    pub problems: Vec<LoanProblem>,
    pub of_generic_results: Vec<LoanProblem>,
    pub kept_arm_binders: FxHashSet<BindingId>,
}

impl BodyFindings {
    pub fn merged(mut self, other: Self) -> Self {
        self.problems.extend(other.problems);
        self.of_generic_results.extend(other.of_generic_results);
        self.kept_arm_binders.extend(other.kept_arm_binders);
        self
    }
}
