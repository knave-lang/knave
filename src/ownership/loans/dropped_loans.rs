use std::collections::BTreeSet;

use rustc_hash::FxHashSet;

use super::drop_ranges::DropRange;
use super::loan_id::LoanId;
use super::point_id::PointId;
use crate::core::BindingId;

pub struct DroppedLoans {
    value: BindingId,
    points: FxHashSet<PointId>,
    loans: BTreeSet<LoanId>,
}

impl DroppedLoans {
    pub fn new(range: DropRange<'_>, loans: BTreeSet<LoanId>) -> Self {
        Self {
            value: range.fill.value(),
            points: range.points,
            loans,
        }
    }

    pub fn value(&self) -> BindingId {
        self.value
    }

    pub fn hold_after(&self, point: PointId, loan: LoanId) -> bool {
        self.loans.contains(&loan) && self.points.contains(&point)
    }
}
