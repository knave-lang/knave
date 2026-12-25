use std::collections::BTreeSet;

use rustc_hash::{FxHashMap, FxHashSet};

use super::loan_id::LoanId;
use super::loan_reach::LoanReach;
use super::point_id::PointId;
use crate::core::BindingId;

#[derive(Default)]
pub struct LoanScopes {
    ended_by_a_replacement: FxHashMap<LoanId, FxHashSet<(BindingId, PointId)>>,
    followed: BTreeSet<BindingId>,
}

impl LoanScopes {
    pub fn of(reach: &LoanReach<'_>) -> Self {
        Self {
            ended_by_a_replacement: reach
                .followed_loans()
                .into_iter()
                .map(|loan| (loan, reach.of(loan)))
                .collect(),
            followed: reach.followed_values(),
        }
    }

    pub fn values_followed_from(&self, loan: LoanId) -> impl Iterator<Item = BindingId> + '_ {
        (self.ended_by_a_replacement.get(&loan).into_iter())
            .flat_map(|_| self.followed.iter().copied())
    }

    pub fn include(&self, loan: LoanId, value: BindingId, before: PointId) -> bool {
        (self.ended_by_a_replacement.get(&loan))
            .is_none_or(|reached| reached.contains(&(value, before)))
    }
}
