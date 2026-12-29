use rustc_hash::FxHashSet;

use super::held_value::HeldValue;
use super::holdings::Holdings;
use super::loan_id::LoanId;
use super::owned_locals::OwnedLocals;
use super::point_id::PointId;
use crate::core::BindingId;

#[derive(Default)]
pub struct RecordedDefinitions {
    locals: OwnedLocals,
    restored: FxHashSet<LoanId>,
    lent: Vec<(PointId, LoanId)>,
    sources: Vec<(PointId, HeldValue)>,
}

impl RecordedDefinitions {
    pub fn record(&mut self, point: PointId, binding: BindingId, held: &Holdings) {
        self.locals.bind(binding);
        self.lent
            .extend(held.loans().map(|(_, loan)| (point, loan)));
        self.sources
            .extend(held.known().values().map(|value| (point, value)));
    }

    pub fn locals(&mut self) -> &mut OwnedLocals {
        &mut self.locals
    }

    pub fn restore(&mut self, loans: impl Iterator<Item = LoanId>) {
        self.restored.extend(loans);
    }

    pub fn ended_by_a_definition(
        &self,
        held: impl Iterator<Item = (BindingId, LoanId)>,
    ) -> FxHashSet<LoanId> {
        if self.locals.none_is_replaced() {
            return FxHashSet::default();
        }
        held.filter(|(binding, _)| self.locals.is_replaced(*binding))
            .map(|(_, loan)| loan)
            .filter(|loan| !self.restored.contains(loan))
            .collect()
    }

    pub fn lent(&self) -> &[(PointId, LoanId)] {
        &self.lent
    }

    pub fn sources(&self) -> &[(PointId, HeldValue)] {
        &self.sources
    }
}

#[cfg(test)]
mod tests {
    use rustc_hash::FxHashSet;

    use super::RecordedDefinitions;
    use crate::core::BindingId;
    use crate::ownership::loans::held_value::HeldValue;
    use crate::ownership::loans::holdings::Holdings;
    use crate::ownership::loans::loan_id::LoanId;
    use crate::ownership::loans::point_id::PointId;

    const PARAMETER: BindingId = BindingId::from_index(1);
    const LOCAL: BindingId = BindingId::from_index(2);
    const REPLACED: LoanId = LoanId::Lent(0);
    const KEPT: LoanId = LoanId::Lent(1);

    struct DefinitionsFixture;

    impl DefinitionsFixture {
        fn with_a_parameter_and_a_local() -> RecordedDefinitions {
            let mut definitions = RecordedDefinitions::default();
            definitions.locals().bind(PARAMETER);
            definitions.record(PointId::new(1), LOCAL, &Holdings::default());
            definitions
        }

        fn ended(definitions: &RecordedDefinitions) -> FxHashSet<LoanId> {
            definitions.ended_by_a_definition([(PARAMETER, REPLACED), (LOCAL, KEPT)].into_iter())
        }
    }

    #[test]
    fn only_a_loan_of_a_binding_defined_again_ends() {
        let mut definitions = DefinitionsFixture::with_a_parameter_and_a_local();
        assert!(DefinitionsFixture::ended(&definitions).is_empty());
        definitions.record(PointId::new(2), PARAMETER, &Holdings::default());
        assert_eq!(
            DefinitionsFixture::ended(&definitions),
            [REPLACED].into_iter().collect()
        );
    }

    #[test]
    fn a_restored_loan_never_ends_at_a_definition() {
        let mut definitions = DefinitionsFixture::with_a_parameter_and_a_local();
        definitions.record(PointId::new(2), PARAMETER, &Holdings::default());
        definitions.record(PointId::new(3), LOCAL, &Holdings::default());
        definitions.restore([REPLACED].into_iter());
        assert_eq!(
            DefinitionsFixture::ended(&definitions),
            [KEPT].into_iter().collect()
        );
    }

    #[test]
    fn a_definition_records_each_loan_and_each_value_it_takes() {
        let mut definitions = RecordedDefinitions::default();
        let point = PointId::new(2);
        let value = HeldValue::of(PARAMETER);
        let held = Holdings::from(KEPT).merged(Holdings::from(value));
        definitions.record(point, LOCAL, &held);
        assert_eq!(definitions.lent(), [(point, KEPT)]);
        assert_eq!(definitions.sources(), [(point, value)]);
    }
}
