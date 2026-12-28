use rustc_hash::FxHashSet;

use super::implemented_methods::ImplementedMethods;
use super::method_signature::MethodSignature;
use super::shared_lifetimes::SharedLifetimes;
use crate::core::BindingId;
use crate::types::{ResultRegions, TypedDefinition, TypedExprKind, TypedLambda, TypedProgram};

pub struct SharedParameters<'p> {
    program: &'p TypedProgram,
    methods: ImplementedMethods<'p>,
}

impl<'p> SharedParameters<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            methods: ImplementedMethods::new(program),
        }
    }

    pub fn of(&self, definition: &TypedDefinition) -> FxHashSet<BindingId> {
        let TypedExprKind::Fn(lambda) = &definition.value.kind else {
            return FxHashSet::default();
        };
        if self.methods.is_method(definition.binding) {
            self.of_method(definition, lambda)
        } else {
            self.of_function(definition, lambda)
        }
    }

    fn of_method(
        &self,
        definition: &TypedDefinition,
        lambda: &TypedLambda,
    ) -> FxHashSet<BindingId> {
        let lifetimes = self
            .program
            .ownership
            .method_lifetimes
            .of(definition.binding);
        let method = MethodSignature {
            definition,
            ty: &definition.value.ty,
            receiver: self.methods.receiver(definition.binding),
        };
        let shared = SharedLifetimes::new(self.program);
        if (shared.result_tie_of_method(&method, &lifetimes)).is_named() {
            shared.parameters_of_method(lambda, &lifetimes)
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
