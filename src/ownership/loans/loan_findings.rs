use rustc_hash::FxHashSet;

use super::body_findings::BodyFindings;
use super::loan_problems::LoanProblems;
use crate::core::BindingId;

pub struct LoanFindings {
    pub problems: LoanProblems,
    pub kept_arm_binders: FxHashSet<BindingId>,
}

impl From<BodyFindings> for LoanFindings {
    fn from(found: BodyFindings) -> Self {
        Self {
            problems: LoanProblems::one_per_place(found.problems),
            kept_arm_binders: found.kept_arm_binders,
        }
    }
}
