use rustc_hash::FxHashMap;

use super::loan_problems::LoanProblem;
use crate::core::BindingId;
use crate::types::owners::NameHome;

#[derive(Default)]
pub struct BodyFindings {
    pub problems: Vec<LoanProblem>,
    pub kept_arm_binders: FxHashMap<BindingId, NameHome>,
}

impl BodyFindings {
    pub fn merged(mut self, other: Self) -> Self {
        self.problems.extend(other.problems);
        self.kept_arm_binders.extend(other.kept_arm_binders);
        self
    }
}
