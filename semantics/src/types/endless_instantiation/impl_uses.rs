use rustc_hash::FxHashSet;

use super::{ImplArguments, Implementations, Instance, PassedInstance, RequiredInstances};
use crate::core::BindingId;
use crate::types::function_uses::StructPassage;
use crate::types::ty::{GenericId, GenericParam, Type};
use crate::types::typed::TypedProgram;
use crate::types::typed_trait_impl::TypedTraitImpl;

pub(super) struct ImplUses<'p> {
    program: &'p TypedProgram,
    implementations: &'p Implementations<'p>,
    passed_by: Option<StructPassage>,
    met: FxHashSet<(BindingId, Type, Option<StructPassage>)>,
    arguments: ImplArguments,
}

impl<'p> ImplUses<'p> {
    pub(super) fn new(program: &'p TypedProgram, implementations: &'p Implementations<'p>) -> Self {
        Self {
            program,
            implementations,
            passed_by: None,
            met: FxHashSet::default(),
            arguments: ImplArguments::default(),
        }
    }

    pub(super) fn in_instances<'i>(
        mut self,
        instances: impl Iterator<Item = &'i Instance>,
    ) -> Self {
        for instance in instances {
            self.enter(instance);
        }
        self
    }

    pub(super) fn passed_in(mut self, passed: &[PassedInstance]) -> ImplArguments {
        for PassedInstance {
            instance,
            passed_by,
        } in passed
        {
            self.passed_by = Some(*passed_by);
            self.enter(instance);
        }
        self.arguments
    }

    fn enter(&mut self, instance: &Instance) {
        if instance.arguments().is_empty() {
            return;
        }
        let method = instance.definition();
        if let Some(implementation) = self.implementations.implementing(method) {
            self.apply(implementation, instance.arguments());
        }
        if let Some(definition) = self.implementations.definition(method) {
            self.meet_bounds(&definition.scheme.params, instance.arguments());
        }
    }

    fn meet_bounds(&mut self, params: &[GenericParam], arguments: &[Type]) {
        for (param, argument) in params.iter().zip(arguments) {
            for bound in &param.bounds {
                self.meet(bound.binding, argument);
            }
        }
    }

    fn meet(&mut self, trait_binding: BindingId, implementor: &Type) {
        let met = (trait_binding, implementor.clone(), self.passed_by);
        if !self.met.insert(met) {
            return;
        }
        match (self.implementations).selected(trait_binding, implementor) {
            Some(selected) => self.apply(selected.implementation(), selected.arguments()),
            None => self.meet_through_parts(trait_binding, implementor),
        }
    }

    fn meet_through_parts(&mut self, trait_binding: BindingId, implementor: &Type) {
        let required = RequiredInstances::new(self.program, self.implementations);
        for instance in required.of_trait(trait_binding, implementor) {
            self.enter(&instance);
        }
    }

    fn apply(&mut self, implementation: &TypedTraitImpl, arguments: &[Type]) {
        for method in &implementation.methods {
            if let Some(definition) = self.implementations.definition(method.binding) {
                for (param, argument) in definition.scheme.params.iter().zip(arguments) {
                    self.give(param.id, argument);
                }
            }
        }
        self.meet_bounds(&implementation.params, arguments);
    }

    fn give(&mut self, parameter: GenericId, argument: &Type) {
        match self.passed_by {
            Some(passed_by) => self.arguments.pass(parameter, argument, passed_by),
            None => self.arguments.give(parameter, argument),
        }
    }
}
