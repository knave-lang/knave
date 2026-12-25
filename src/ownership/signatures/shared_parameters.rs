use rustc_hash::FxHashSet;

use super::method_elisions::{MethodElisions, TraitMethodElisions};
use super::method_signature::MethodSignature;
use super::shared_lifetimes::SharedLifetimes;
use crate::core::BindingId;
use crate::types::{
    DefinitionTable, ResultRegions, TypedDefinition, TypedExprKind, TypedLambda, TypedProgram,
};

pub struct SharedParameters<'p> {
    program: &'p TypedProgram,
    definitions: &'p DefinitionTable<'p>,
    elisions: TraitMethodElisions,
}

impl<'p> SharedParameters<'p> {
    pub fn new(program: &'p TypedProgram, definitions: &'p DefinitionTable<'p>) -> Self {
        Self {
            program,
            definitions,
            elisions: TraitMethodElisions::new(program),
        }
    }

    pub fn of(&self, definition: &TypedDefinition) -> FxHashSet<BindingId> {
        let TypedExprKind::Fn(lambda) = &definition.value.kind else {
            return FxHashSet::default();
        };
        let methods = MethodElisions::new(self.program, self.definitions, &self.elisions);
        if methods.is_method(definition.binding) {
            self.of_method(&methods, definition, lambda)
        } else {
            self.of_function(definition, lambda)
        }
    }

    fn of_method(
        &self,
        methods: &MethodElisions<'_, 'p>,
        definition: &TypedDefinition,
        lambda: &TypedLambda,
    ) -> FxHashSet<BindingId> {
        let lifetimes = methods.lifetimes(definition.binding);
        let method = MethodSignature {
            definition,
            ty: &definition.value.ty,
            receiver: methods.receiver(definition.binding),
        };
        if SharedLifetimes::new(self.program).is_named_by_method(&method, &lifetimes) {
            methods.shared_parameters(lambda, &lifetimes)
        } else {
            FxHashSet::default()
        }
    }

    fn of_function(
        &self,
        definition: &TypedDefinition,
        lambda: &TypedLambda,
    ) -> FxHashSet<BindingId> {
        if SharedLifetimes::new(self.program).is_named_by_function(definition, lambda) {
            ResultRegions::of(&self.program.ownership.regions, lambda).sharing()
        } else {
            FxHashSet::default()
        }
    }
}
