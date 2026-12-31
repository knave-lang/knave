use rustc_hash::{FxHashMap, FxHashSet};

use super::defined_local::DefinedLocal;
use super::definition_kind::DefinitionKind;
use super::owned_locals::OwnedLocals;
use crate::core::BindingId;
use crate::ownership::loans::holdings::Holdings;
use crate::ownership::loans::loan_id::LoanId;
use crate::ownership::loans::point_id::PointId;

#[derive(Default)]
pub struct RecordedDefinitions {
    locals: OwnedLocals,
    replacements: FxHashMap<BindingId, Vec<PointId>>,
    lent: Vec<(PointId, LoanId)>,
}

impl RecordedDefinitions {
    pub fn record(&mut self, point: PointId, local: DefinedLocal<'_>, held: &Holdings) {
        self.locals.bind(local.binding);
        if local.kind == DefinitionKind::Replaced {
            (self.replacements.entry(local.binding).or_default()).push(point);
        }
        self.lent
            .extend(held.known().loans().map(|(_, loan)| (point, loan)));
    }

    pub fn locals(&mut self) -> &mut OwnedLocals {
        &mut self.locals
    }

    pub fn ended_by_a_definition(
        &self,
        held: impl Iterator<Item = (BindingId, LoanId)>,
    ) -> FxHashSet<LoanId> {
        if self.replace_no_local() {
            return FxHashSet::default();
        }
        held.filter(|(binding, _)| self.locals.is_replaced(*binding))
            .map(|(_, loan)| loan)
            .collect()
    }

    pub fn replace_no_local(&self) -> bool {
        self.locals.none_is_replaced()
    }

    pub fn replacements_of(&self, value: BindingId) -> impl Iterator<Item = PointId> + '_ {
        (self.replacements.get(&value).into_iter().flatten()).copied()
    }

    pub fn lent(&self) -> &[(PointId, LoanId)] {
        &self.lent
    }
}

#[cfg(test)]
mod tests {
    use rustc_hash::FxHashSet;

    use super::RecordedDefinitions;
    use crate::core::{BindingId, PrimitiveType};
    use crate::ownership::loans::held_value::HeldValue;
    use crate::ownership::loans::holdings::Holdings;
    use crate::ownership::loans::loan_id::LoanId;
    use crate::ownership::loans::locals::{DefinedLocal, DefinitionKind};
    use crate::ownership::loans::point_id::PointId;
    use crate::types::Type;

    const PARAMETER: BindingId = BindingId::from_index(1);
    const LOCAL: BindingId = BindingId::from_index(2);
    const REPLACED: LoanId = LoanId::Lent(0);
    const KEPT: LoanId = LoanId::Lent(1);

    struct DefinitionsFixture;

    impl DefinitionsFixture {
        const TYPE: Type = Type::Primitive(PrimitiveType::Unit);

        fn with_a_parameter_and_a_local() -> RecordedDefinitions {
            let mut definitions = RecordedDefinitions::default();
            definitions.locals().bind(PARAMETER);
            definitions.record(
                PointId::new(1),
                DefinitionsFixture::bound(LOCAL),
                &Holdings::default(),
            );
            definitions
        }

        fn ended(definitions: &RecordedDefinitions) -> FxHashSet<LoanId> {
            definitions.ended_by_a_definition([(PARAMETER, REPLACED), (LOCAL, KEPT)].into_iter())
        }

        fn replaced(binding: BindingId) -> DefinedLocal<'static> {
            DefinedLocal {
                kind: DefinitionKind::Replaced,
                ..Self::bound(binding)
            }
        }

        fn bound(binding: BindingId) -> DefinedLocal<'static> {
            DefinedLocal {
                binding,
                ty: &Self::TYPE,
                kind: DefinitionKind::Bound,
            }
        }
    }

    #[test]
    fn only_a_loan_of_a_binding_defined_again_ends() {
        let mut definitions = DefinitionsFixture::with_a_parameter_and_a_local();
        assert!(DefinitionsFixture::ended(&definitions).is_empty());
        definitions.record(
            PointId::new(2),
            DefinitionsFixture::bound(PARAMETER),
            &Holdings::default(),
        );
        assert_eq!(
            DefinitionsFixture::ended(&definitions),
            [REPLACED].into_iter().collect()
        );
    }

    #[test]
    fn a_definition_records_each_loan_it_takes() {
        let mut definitions = RecordedDefinitions::default();
        let point = PointId::new(2);
        let value = Holdings::from(HeldValue::of(PARAMETER));
        let held = Holdings::from(KEPT).merged(value);
        definitions.record(point, DefinitionsFixture::bound(LOCAL), &held);
        assert_eq!(definitions.lent(), [(point, KEPT)]);
    }

    #[test]
    fn only_a_replacement_is_a_point_that_replaces_its_local() {
        let mut definitions = DefinitionsFixture::with_a_parameter_and_a_local();
        let replaced_at = PointId::new(2);
        let replaced = DefinitionsFixture::replaced(LOCAL);
        definitions.record(replaced_at, replaced, &Holdings::default());
        let of = |value| definitions.replacements_of(value).collect::<Vec<_>>();
        assert_eq!(of(LOCAL), [replaced_at]);
        assert!(of(PARAMETER).is_empty());
    }
}
