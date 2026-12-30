use rustc_hash::FxHashMap;

use super::point_range::PointRange;
use crate::ownership::loans::loan_id::LoanId;
use crate::ownership::loans::point_id::PointId;

#[derive(Default)]
pub struct PendingLoans {
    in_replacements: FxHashMap<LoanId, Vec<PointRange>>,
    outside_replacements: Vec<(LoanId, PointRange)>,
    open_replacements: usize,
}

impl PendingLoans {
    pub fn open_replacement(&mut self) {
        self.open_replacements += 1;
    }

    pub fn close_replacement(&mut self) {
        self.open_replacements -= 1;
    }

    pub fn hold(&mut self, loan: LoanId, pending: PointRange) {
        if self.open_replacements > 0 {
            self.in_replacements.entry(loan).or_default().push(pending);
        } else {
            self.outside_replacements.push((loan, pending));
        }
    }

    pub fn outside_replacements(&self) -> &[(LoanId, PointRange)] {
        &self.outside_replacements
    }

    pub fn keep_in_a_replacement(&self, loan: LoanId, point: PointId) -> bool {
        (self.in_replacements.get(&loan))
            .is_some_and(|pending| pending.iter().any(|range| range.contains(point)))
    }
}
