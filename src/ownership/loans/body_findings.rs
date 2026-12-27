use rustc_hash::FxHashSet;

use super::loan_problems::LoanProblem;
use crate::core::BindingId;

#[derive(Default)]
pub struct BodyFindings {
    pub problems: Vec<LoanProblem>,
    pub outlived_arm_binders: FxHashSet<BindingId>,
}

impl BodyFindings {
    pub fn merged(mut self, other: Self) -> Self {
        self.problems.extend(other.problems);
        self.outlived_arm_binders.extend(other.outlived_arm_binders);
        self
    }
}
