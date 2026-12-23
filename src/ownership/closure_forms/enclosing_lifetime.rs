use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::types::{
    DefinitionTable, MethodElisions, ParameterRole, ReceiverKind, ResultRegions,
    SignatureLifetimes, TraitMethodElisions, TypedDefinition, TypedExprKind, TypedLambda,
    TypedProgram,
};

pub(super) struct EnclosingLifetime<'p> {
    program: &'p TypedProgram,
    definitions: &'p DefinitionTable<'p>,
}

impl<'p> EnclosingLifetime<'p> {
    pub(super) fn new(program: &'p TypedProgram, definitions: &'p DefinitionTable<'p>) -> Self {
        Self {
            program,
            definitions,
        }
    }

    pub(super) fn parameters_taking_it(
        &self,
        definition: &TypedDefinition,
    ) -> FxHashSet<BindingId> {
        let TypedExprKind::Fn(function) = &definition.value.kind else {
            return FxHashSet::default();
        };
        match self.method_receiver(definition.binding) {
            Some(receiver) => self.of_method(definition, function, receiver),
            None => self.of_function(definition, function),
        }
    }

    fn method_receiver(&self, binding: BindingId) -> Option<Option<ReceiverKind>> {
        let traits = self.program.declarations.traits();
        let implemented = (traits.impls().iter())
            .flat_map(|implementation| &implementation.methods)
            .find(|method| method.binding == binding)
            .map(|method| method.receiver);
        implemented.or_else(|| {
            (traits.definitions().iter())
                .flat_map(|definition| &definition.methods)
                .find(|method| method.declaration() == binding)
                .map(|method| method.receiver)
        })
    }

    fn of_method(
        &self,
        definition: &TypedDefinition,
        method: &TypedLambda,
        receiver: Option<ReceiverKind>,
    ) -> FxHashSet<BindingId> {
        let elisions = TraitMethodElisions::new(self.program);
        let lifetimes = MethodElisions::new(self.program, self.definitions, &elisions)
            .lifetimes(definition.binding);
        if lifetimes.shares_lifetime() {
            return (method.params.iter().enumerate())
                .filter(|(position, _)| lifetimes.takes_shared_lifetime(*position))
                .map(|(_, parameter)| parameter.binding)
                .collect();
        }
        let shares_one = receiver.is_none()
            && SignatureLifetimes::new(self.program)
                .signature_shares_one(&definition.value.ty, &definition.value);
        if shares_one {
            (self.program.ownership.regions).of(ParameterRole::FlowsToResult, method)
        } else {
            FxHashSet::default()
        }
    }

    fn of_function(
        &self,
        definition: &TypedDefinition,
        function: &TypedLambda,
    ) -> FxHashSet<BindingId> {
        let regions = &self.program.ownership.regions;
        let stored = regions.stored(function);
        let shared = stored.with_values(regions.of(ParameterRole::Reassigned, function));
        if SignatureLifetimes::new(self.program).function_shares_one(definition, &shared) {
            ResultRegions::of(regions, function).sharing()
        } else {
            FxHashSet::default()
        }
    }
}
