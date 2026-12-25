use rustc_hash::{FxHashMap, FxHashSet};

use super::loan_id::LoanId;
use super::loan_reach::LoanReach;
use super::point_id::PointId;
use crate::core::BindingId;

pub struct LoanScopes {
    ended_by_a_replacement: FxHashMap<LoanId, FxHashSet<(BindingId, PointId)>>,
}

impl LoanScopes {
    pub fn of(reach: &LoanReach<'_>) -> Self {
        Self {
            ended_by_a_replacement: reach
                .replaced_loans()
                .into_iter()
                .map(|loan| (loan, reach.of(loan)))
                .collect(),
        }
    }

    pub fn include(&self, loan: LoanId, value: BindingId, before: PointId) -> bool {
        (self.ended_by_a_replacement.get(&loan))
            .is_none_or(|reached| reached.contains(&(value, before)))
    }
}
