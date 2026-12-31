use rustc_hash::FxHashMap;

use super::point_range::PointRange;
use crate::ownership::loans::loan_id::LoanId;
use crate::ownership::loans::point_id::PointId;

#[derive(Default)]
pub struct LoanRanges {
    ranges: FxHashMap<LoanId, Vec<PointRange>>,
}

impl LoanRanges {
    pub fn add(&mut self, loan: LoanId, range: PointRange) {
        self.ranges.entry(loan).or_default().push(range);
    }

    pub fn include(&self, loan: LoanId) -> bool {
        self.ranges.contains_key(&loan)
    }

    pub fn hold_at(&self, loan: LoanId, point: PointId) -> bool {
        (self.ranges.get(&loan))
            .is_some_and(|ranges| ranges.iter().any(|range| range.contains(point)))
    }
}

#[cfg(test)]
mod tests {
    use super::LoanRanges;
    use crate::ownership::loans::loan_id::LoanId;
    use crate::ownership::loans::pending::PointRange;
    use crate::ownership::loans::point_id::PointId;

    const LOAN: LoanId = LoanId::Lent(0);
    const OTHER: LoanId = LoanId::Lent(1);

    #[test]
    fn a_loan_is_held_only_at_the_points_of_its_own_ranges() {
        let mut ranges = LoanRanges::default();
        ranges.add(LOAN, PointRange::at(PointId::new(1)));
        ranges.add(LOAN, PointRange::at(PointId::new(3)));
        ranges.add(OTHER, PointRange::at(PointId::new(2)));
        let held: Vec<bool> = (0..5)
            .map(|index| ranges.hold_at(LOAN, PointId::new(index)))
            .collect();
        assert_eq!(held, [false, true, false, true, false]);
    }

    #[test]
    fn only_a_loan_with_a_range_is_included() {
        let mut ranges = LoanRanges::default();
        ranges.add(LOAN, PointRange::at(PointId::ENTRY));
        assert!(ranges.include(LOAN) && !ranges.include(OTHER));
    }
}
