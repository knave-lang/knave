use rustc_hash::FxHashSet;

use super::body_findings::BodyFindings;
use super::loan_problems::LoanProblems;
use crate::core::BindingId;

pub struct LoanFindings {
    pub problems: LoanProblems,
    pub outlived_arm_binders: FxHashSet<BindingId>,
}

impl From<BodyFindings> for LoanFindings {
    fn from(found: BodyFindings) -> Self {
        Self {
            problems: LoanProblems::one_per_place(found.problems),
            outlived_arm_binders: found.outlived_arm_binders,
        }
    }
}
