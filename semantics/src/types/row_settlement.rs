use rustc_hash::FxHashMap;

use super::fields::FieldReadSelection;
use super::obligations::{OpenItemSearch, Selection};
use super::traits::TraitTable;
use super::ty::{Bound, Type, TypeVar};
use super::unifier::Unifier;

pub struct RowSettlement<'c> {
    unifier: &'c Unifier,
    traits: &'c TraitTable,
}

impl<'c> RowSettlement<'c> {
    pub fn new(unifier: &'c Unifier, traits: &'c TraitTable) -> Self {
        Self { unifier, traits }
    }

    pub fn select(&self, bound: &Bound, implementor: &Type) -> Selection {
        if FieldReadSelection::reads_field(self.traits, bound) {
            return FieldReadSelection::new(self.unifier).select(self.traits, bound, implementor);
        }
        match self.traits.rows(bound.binding).select(bound, implementor) {
            Selection::Undecided => self.settle(bound, implementor),
            decided => decided,
        }
    }

    fn settle(&self, bound: &Bound, implementor: &Type) -> Selection {
        if !self.settles_by_lone_row(bound, implementor) {
            return Selection::Undecided;
        }
        self.traits
            .rows(bound.binding)
            .settle_lone_row(bound, implementor)
            .unwrap_or(Selection::Undecided)
    }

    fn settles_by_lone_row(&self, bound: &Bound, implementor: &Type) -> bool {
        self.opens_an_item_of_a_known_implementor(bound, implementor)
            || self.opens_only_literals(bound)
    }

    fn opens_an_item_of_a_known_implementor(&self, bound: &Bound, implementor: &Type) -> bool {
        OpenItemSearch::new(self.unifier).variable(bound).is_some()
            && self.admits_only_literals(&self.unifier.substitution().resolve(implementor))
    }

    fn opens_only_literals(&self, bound: &Bound) -> bool {
        bound.argument.as_ref().is_some_and(|argument| {
            let resolved = self.unifier.substitution().resolve(argument);
            resolved.has_vars() && self.admits_only_literals(&resolved)
        })
    }

    pub fn shown_argument(&self, bound: &Bound) -> Option<Type> {
        (bound.argument.as_ref()).map(|argument| self.at_defaults(argument))
    }

    fn at_defaults(&self, value: &Type) -> Type {
        let resolved = self.unifier.substitution().resolve(value);
        let mut defaults = FxHashMap::default();
        self.collect_defaults(&resolved, &mut defaults);
        resolved.substitute_vars(&defaults)
    }

    fn collect_defaults(&self, value: &Type, defaults: &mut FxHashMap<TypeVar, Type>) {
        if let Type::Var(var) = value
            && let Some(literal) = self.unifier.substitution().literal_kind(*var)
        {
            defaults.insert(*var, literal.default_type());
        }
        for part in value.parts() {
            self.collect_defaults(part, defaults);
        }
    }

    fn admits_only_literals(&self, value: &Type) -> bool {
        match value {
            Type::Var(var) => self.unifier.substitution().literal_kind(*var).is_some(),
            _ => value
                .parts()
                .into_iter()
                .all(|part| self.admits_only_literals(part)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::{BindingArena, BindingId, BindingInfo, BindingKind, ModuleId, PrimitiveType};
    use crate::types::obligations::Implementor;
    use crate::types::traits::LoweredRows;
    use crate::types::traits::RustTrait;
    use crate::types::ty::Scheme;
    use crate::types::unifier::LiteralKind;

    struct RowSettlementFixture {
        unifier: Unifier,
        traits: TraitTable,
        holds: BindingId,
        list: BindingId,
    }

    impl RowSettlementFixture {
        fn new() -> Self {
            let mut bindings = BindingArena::default();
            let holds = bindings.add(BindingInfo::new(
                "Holds".into(),
                BindingKind::Trait(ModuleId::new(0)),
                None,
            ));
            let list = bindings.add(BindingInfo::new(
                "list".into(),
                BindingKind::TypeVariable,
                None,
            ));
            let mut fixture = Self {
                unifier: Unifier::default(),
                traits: TraitTable::default(),
                holds,
                list,
            };
            fixture.add_holds();
            fixture
        }

        fn add_holds(&mut self) {
            let byte = Type::Primitive(PrimitiveType::U8);
            let rows = [
                (PrimitiveType::I64, byte.clone()),
                (
                    PrimitiveType::U16,
                    Type::Named(self.list, vec![byte.clone()]),
                ),
                (PrimitiveType::I32, byte),
                (PrimitiveType::I32, Type::Primitive(PrimitiveType::Bool)),
            ];
            self.traits.add(
                self.holds,
                RustTrait::written(
                    "Holds".into(),
                    None,
                    LoweredRows::new(
                        rows.into_iter()
                            .map(|(implementor, second)| Implementor {
                                scheme: Scheme::monomorphic(Type::Primitive(implementor)),
                                argument: Some(second),
                            })
                            .collect(),
                        Vec::new(),
                    ),
                ),
            );
        }

        fn settled(&self, implementor: PrimitiveType, argument: Type) -> Option<Type> {
            self.settled_at(&Type::Primitive(implementor), argument)
        }

        fn settled_at(&self, implementor: &Type, argument: Type) -> Option<Type> {
            let bound = Bound::with_argument(self.holds, argument);
            match RowSettlement::new(&self.unifier, &self.traits).select(&bound, implementor) {
                Selection::Implemented { argument, .. } => argument,
                Selection::Undecided | Selection::Missing => None,
            }
        }
    }

    #[test]
    fn a_literal_takes_the_type_of_the_one_fitting_row() {
        let mut fixture = RowSettlementFixture::new();
        let literal = fixture
            .unifier
            .variables()
            .fresh_literal(LiteralKind::Integer);
        assert_eq!(
            fixture.settled(PrimitiveType::I64, literal),
            Some(Type::Primitive(PrimitiveType::U8))
        );
    }

    #[test]
    fn a_variable_at_a_known_implementor_takes_the_type_of_the_one_fitting_row() {
        let mut fixture = RowSettlementFixture::new();
        let open = fixture.unifier.variables().fresh();
        assert_eq!(
            fixture.settled(PrimitiveType::I64, open),
            Some(Type::Primitive(PrimitiveType::U8))
        );
    }

    #[test]
    fn a_variable_that_two_rows_fit_stays_open() {
        let mut fixture = RowSettlementFixture::new();
        let open = fixture.unifier.variables().fresh();
        assert_eq!(fixture.settled(PrimitiveType::I32, open), None);
    }

    #[test]
    fn a_variable_at_an_open_implementor_stays_open() {
        let mut fixture = RowSettlementFixture::new();
        let (implementor, open) = (
            fixture.unifier.variables().fresh(),
            fixture.unifier.variables().fresh(),
        );
        assert_eq!(fixture.settled_at(&implementor, open), None);
    }

    #[test]
    fn a_literal_inside_the_argument_takes_its_part_of_the_row() {
        let mut fixture = RowSettlementFixture::new();
        let literal = fixture
            .unifier
            .variables()
            .fresh_literal(LiteralKind::Integer);
        let list = Type::Named(fixture.list, vec![literal]);
        assert_eq!(
            fixture.settled(PrimitiveType::U16, list),
            Some(Type::Named(
                fixture.list,
                vec![Type::Primitive(PrimitiveType::U8)]
            ))
        );
    }
}
