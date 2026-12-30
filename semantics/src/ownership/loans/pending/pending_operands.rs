use super::pending_loans::PendingLoans;
use super::pending_points::PendingPoints;
use super::point_range::PointRange;
use crate::ownership::loans::held_value::HeldValue;
use crate::ownership::loans::holdings::Holdings;

#[derive(Default)]
pub struct PendingOperands {
    values: Vec<(HeldValue, PointRange)>,
    carried: Vec<(HeldValue, PointRange)>,
    loans: PendingLoans,
}

impl PendingOperands {
    pub fn loans(&self) -> &PendingLoans {
        &self.loans
    }

    pub fn loans_mut(&mut self) -> &mut PendingLoans {
        &mut self.loans
    }

    pub fn carry(&mut self, held: &Holdings, carried: PointRange) {
        self.carried
            .extend(held.known().values().map(|value| (value, carried)));
    }

    pub fn hold(&mut self, held: &Holdings, pending: PendingPoints) {
        let of_values = pending.of_values();
        self.values
            .extend(held.known().values().map(|value| (value, of_values)));
        if let Some(of_loans) = pending.of_loans() {
            for (_, loan) in held.loans() {
                self.loans.hold(loan, of_loans);
            }
        }
    }

    pub fn values(&self) -> &[(HeldValue, PointRange)] {
        &self.values
    }

    pub fn values_in_transit(&self) -> impl Iterator<Item = &(HeldValue, PointRange)> {
        self.values.iter().chain(&self.carried)
    }
}

#[cfg(test)]
mod tests {
    use super::PendingOperands;
    use crate::core::BindingId;
    use crate::ownership::loans::control_flow_graph::ControlFlowGraph;
    use crate::ownership::loans::held_value::HeldValue;
    use crate::ownership::loans::holdings::Holdings;
    use crate::ownership::loans::loan_id::LoanId;
    use crate::ownership::loans::pending::{PendingPoints, PointRange};
    use crate::ownership::loans::point_id::PointId;

    const LOAN: LoanId = LoanId::Lent(0);

    struct PendingFixture;

    impl PendingFixture {
        fn pending() -> PendingPoints {
            PendingPoints::until_the_call(PointId::new(1), PointId::new(3))
        }

        fn points_that_hold(operands: &PendingOperands) -> Vec<PointId> {
            let mut graph = ControlFlowGraph::default();
            (1..5).fold(PointId::ENTRY, |last, _| graph.join(&[last]));
            let graph = graph.finished();
            (0..5)
                .map(PointId::new)
                .filter(|point| (operands.loans()).keep_in_a_replacement(LOAN, (*point, &graph)))
                .collect()
        }
    }

    #[test]
    fn a_loan_is_pending_after_its_operand_until_the_call_inside_a_replacement() {
        let mut operands = PendingOperands::default();
        operands.loans_mut().open_replacement();
        operands.hold(&Holdings::from(LOAN), PendingFixture::pending());
        assert_eq!(
            PendingFixture::points_that_hold(&operands),
            [PointId::new(2), PointId::new(3)]
        );
    }

    #[test]
    fn a_loan_outside_every_replacement_is_listed_apart() {
        let mut operands = PendingOperands::default();
        operands.loans_mut().open_replacement();
        operands.loans_mut().close_replacement();
        operands.hold(&Holdings::from(LOAN), PendingFixture::pending());
        assert!(PendingFixture::points_that_hold(&operands).is_empty());
        let outside = operands.loans().outside_replacements();
        assert_eq!(
            outside.iter().map(|(loan, _)| *loan).collect::<Vec<_>>(),
            [LOAN]
        );
    }

    #[test]
    fn a_loan_of_the_last_operand_is_not_pending() {
        let mut operands = PendingOperands::default();
        let last = PendingPoints::until_the_call(PointId::new(2), PointId::new(3));
        operands.hold(&Holdings::from(LOAN), last);
        assert!(operands.loans().outside_replacements().is_empty());
    }

    #[test]
    fn a_carried_value_is_in_transit_and_not_pending() {
        let value = HeldValue::of(BindingId::from_index(1));
        let mut operands = PendingOperands::default();
        operands.carry(
            &Holdings::from(value),
            PointRange::new(PointId::ENTRY, PointId::ENTRY),
        );
        assert!(operands.values().is_empty());
        assert_eq!(operands.values_in_transit().count(), 1);
    }

    #[test]
    fn a_value_is_pending_inside_and_outside_a_replacement() {
        let value = HeldValue::of(BindingId::from_index(1));
        let mut operands = PendingOperands::default();
        operands.hold(&Holdings::from(value), PendingFixture::pending());
        let held: Vec<HeldValue> = operands.values().iter().map(|(value, _)| *value).collect();
        assert_eq!(held, [value]);
    }
}
