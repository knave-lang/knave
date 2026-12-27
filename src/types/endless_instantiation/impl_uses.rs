use rustc_hash::FxHashSet;

use super::{ImplArguments, Implementations, Instance, RequiredInstances};
use crate::core::BindingId;
use crate::types::ty::{GenericParam, Type};
use crate::types::typed::{TypedDefinition, TypedProgram};
use crate::types::typed_trait_impl::TypedTraitImpl;

pub(super) struct ImplUses<'p> {
    program: &'p TypedProgram,
    implementations: &'p Implementations<'p>,
    met: FxHashSet<(BindingId, Type)>,
    arguments: ImplArguments,
}

impl<'p> ImplUses<'p> {
    pub(super) fn new(program: &'p TypedProgram, implementations: &'p Implementations<'p>) -> Self {
        Self {
            program,
            implementations,
            met: FxHashSet::default(),
            arguments: ImplArguments::in_program(program),
        }
    }

    pub(super) fn in_instances<'i>(
        mut self,
        instances: impl Iterator<Item = &'i Instance>,
    ) -> ImplArguments {
        for instance in instances.filter(|instance| !instance.arguments().is_empty()) {
            self.enter(instance);
        }
        self.arguments
    }

    fn enter(&mut self, instance: &Instance) {
        let method = instance.definition();
        if let Some(implementation) = self.implementations.implementing(method) {
            self.apply(implementation, instance.arguments());
        }
        if let Some(definition) = self.implementations.definition(method) {
            self.meet_bounds(&definition.scheme.params, instance.arguments());
            self.meet_declaring_trait(definition, instance);
        }
    }

    fn meet_declaring_trait(&mut self, definition: &TypedDefinition, default: &Instance) {
        let methods = self.program.declarations.traits().methods();
        let declaring = methods.trait_defining(definition.binding);
        if let (Some(declaring), [implementor]) = (declaring, default.arguments()) {
            self.meet(declaring, implementor);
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
        if !self.met.insert((trait_binding, implementor.clone())) {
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
                    self.arguments.give(param.id, argument);
                }
            }
        }
        self.meet_bounds(&implementation.params, arguments);
    }
}
