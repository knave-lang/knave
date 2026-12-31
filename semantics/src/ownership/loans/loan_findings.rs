use rustc_hash::FxHashMap;

use super::body_findings::BodyFindings;
use super::loan_problems::LoanProblems;
use crate::core::BindingId;
use crate::types::owners::NameHome;

pub struct LoanFindings {
    pub problems: LoanProblems,
    pub kept_arm_binders: FxHashMap<BindingId, NameHome>,
}

impl From<BodyFindings> for LoanFindings {
    fn from(found: BodyFindings) -> Self {
        Self {
            problems: LoanProblems::one_per_place(found.problems),
            kept_arm_binders: found.kept_arm_binders,
        }
    }
}
