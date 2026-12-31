use super::loan_ranges::LoanRanges;
use super::point_range::PointRange;
use crate::ownership::loans::loan_id::LoanId;
use crate::ownership::loans::point_graph::PointGraph;
use crate::ownership::loans::point_id::PointId;

#[derive(Default)]
pub struct PendingLoans {
    in_replacements: LoanRanges,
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
            self.in_replacements.add(loan, pending);
        } else {
            self.outside_replacements.push((loan, pending));
        }
    }

    pub fn outside_replacements(&self) -> &[(LoanId, PointRange)] {
        &self.outside_replacements
    }

    pub fn keep_in_a_replacement(&self, loan: LoanId, at: (PointId, &PointGraph)) -> bool {
        let (point, graph) = at;
        self.in_replacements.hold_at(loan, point, graph)
    }
}
