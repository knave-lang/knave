use super::point_range::PointRange;
use crate::ownership::loans::point_id::PointId;

#[derive(Clone, Copy)]
pub struct PendingPoints {
    of_values: PointRange,
    of_loans: Option<PointRange>,
}

impl PendingPoints {
    pub fn until_the_call(operand_end: PointId, call: PointId) -> Self {
        let of_values = PointRange::new(operand_end, call);
        let has_a_later_operand = operand_end.next() != call;
        Self {
            of_values,
            of_loans: has_a_later_operand.then(|| of_values.after_its_first_point()),
        }
    }

    pub fn through_a_later_part(built_end: PointId, part_end: PointId) -> Self {
        let part = PointRange::new(built_end, part_end).after_its_first_point();
        Self {
            of_values: part,
            of_loans: Some(part),
        }
    }

    pub fn on_every_path(self) -> Self {
        Self {
            of_values: self.of_values.on_every_path(),
            of_loans: self.of_loans.map(PointRange::on_every_path),
        }
    }

    pub fn of_values(&self) -> PointRange {
        self.of_values
    }

    pub fn of_loans(&self) -> Option<PointRange> {
        self.of_loans
    }
}

#[cfg(test)]
mod tests {
    use super::PendingPoints;
    use crate::ownership::loans::point_id::PointId;

    struct PointsFixture;

    impl PointsFixture {
        fn of_loans(pending: PendingPoints) -> Vec<usize> {
            (pending.of_loans().into_iter())
                .flat_map(|range| range.points())
                .map(PointId::index)
                .collect()
        }
    }

    #[test]
    fn a_loan_waits_for_the_call_after_its_operand() {
        let pending = PendingPoints::until_the_call(PointId::new(1), PointId::new(3));
        assert_eq!(PointsFixture::of_loans(pending), [2, 3]);
    }

    #[test]
    fn a_loan_of_the_last_operand_waits_nowhere() {
        let pending = PendingPoints::until_the_call(PointId::new(2), PointId::new(3));
        assert!(PointsFixture::of_loans(pending).is_empty());
    }

    #[test]
    fn a_loan_waits_at_every_point_of_a_later_part() {
        let of_a_part_that_ends_at = |end| {
            PointsFixture::of_loans(PendingPoints::through_a_later_part(
                PointId::new(1),
                PointId::new(end),
            ))
        };
        assert!(of_a_part_that_ends_at(1).is_empty());
        assert_eq!(of_a_part_that_ends_at(2), [2]);
        assert_eq!(of_a_part_that_ends_at(3), [2, 3]);
    }
}
