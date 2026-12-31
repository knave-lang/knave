use super::read_variables::ReadVariables;
use crate::core::BindingId;
use crate::types::fields::{FieldTraitBindings, SharedField};
use crate::types::generic_registry::GenericRegistry;
use crate::types::ty::{Bound, GenericParam, Type, TypeVar};
use crate::types::unifier::Unifier;

pub(super) struct ReadVariablesFixture {
    field_traits: FieldTraitBindings,
    unifier: Unifier,
    generics: GenericRegistry,
}

impl ReadVariablesFixture {
    pub(super) const HAS_NAME: BindingId = BindingId::from_index(0);

    pub(super) fn new() -> Self {
        let mut field_traits = FieldTraitBindings::default();
        field_traits.record(
            "name".into(),
            SharedField::new(Self::HAS_NAME, Box::new([])),
        );
        Self {
            field_traits,
            unifier: Unifier::default(),
            generics: GenericRegistry::default(),
        }
    }

    pub(super) fn fresh_var(&mut self) -> TypeVar {
        let Type::Var(var) = self.unifier.variables().fresh() else {
            unreachable!("a fresh type is a variable");
        };
        var
    }

    pub(super) fn add_bound(&mut self, var: TypeVar, bound: Bound) {
        self.unifier.variables().state_mut(var).bounds.add(bound);
    }

    pub(super) fn declare(&mut self, name: &str, bounds: Vec<Bound>) -> GenericParam {
        self.generics.declare(name, bounds)
    }

    pub(super) fn generics(&self) -> &GenericRegistry {
        &self.generics
    }

    pub(super) fn read_variables(&self) -> ReadVariables<'_> {
        ReadVariables::new(&self.field_traits, &self.unifier, &self.generics)
    }
}
