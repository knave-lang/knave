use rustc_hash::FxHashSet;

use super::closure_uses::{ClosureHandlers, ClosureUses};
use super::held_closures::OpaqueClosures;
use super::kept_passes::KeptPasses;
use super::method_definitions::MethodDefinitions;
use crate::core::BindingId;
use crate::types::{ClosureKind, TypedDefinition, TypedExprKind, TypedModule, TypedProgram};

#[derive(Default)]
pub(super) struct CarriedClosures {
    parameters: FxHashSet<BindingId>,
    handlers: ClosureHandlers,
    function_parameters: FxHashSet<BindingId>,
    function_pointers: FxHashSet<BindingId>,
    opaque: FxHashSet<BindingId>,
}

impl CarriedClosures {
    pub(super) fn of(uses: &ClosureUses, inferred: impl Iterator<Item = BindingId>) -> Self {
        let parameters = if uses.handlers().callers.is_empty() {
            FxHashSet::default()
        } else {
            uses.carried_among(inferred)
        };
        Self {
            parameters,
            handlers: uses.handlers().clone(),
            ..Self::default()
        }
    }

    pub(super) fn taken_by_functions(
        self,
        program: &TypedProgram,
        modules: &[TypedModule],
    ) -> Self {
        Self {
            function_parameters: Self::closures_that_functions_take(program, modules),
            function_pointers: program.ownership.stored_function_parameters.clone(),
            opaque: OpaqueClosures::in_modules(program, modules, &self.handlers.callers_of_makers)
                .into_bindings(),
            ..self
        }
    }

    fn closures_that_functions_take(
        program: &TypedProgram,
        modules: &[TypedModule],
    ) -> FxHashSet<BindingId> {
        let methods = MethodDefinitions::of(program);
        (modules.iter())
            .flat_map(|module| &module.definitions)
            .filter(|definition| !methods.contains(definition.binding))
            .filter_map(|definition| match &definition.value.kind {
                TypedExprKind::Fn(lambda) => Some(&lambda.params),
                _ => None,
            })
            .flatten()
            .filter(|parameter| parameter.ty.holds_function())
            .map(|parameter| parameter.binding)
            .collect()
    }

    pub(super) fn kept_passes<'p>(&self, parameters: &'p [BindingId]) -> KeptPasses<'p> {
        if (parameters.iter()).any(|parameter| self.function_parameters.contains(parameter)) {
            KeptPasses::OfAnyKind
        } else {
            KeptPasses::LimitedFor(parameters)
        }
    }

    pub(super) fn parameters(&self) -> impl Iterator<Item = BindingId> {
        self.parameters.iter().copied()
    }

    pub(super) fn contains(&self, parameter: BindingId) -> bool {
        self.parameters.contains(&parameter)
    }

    pub(super) fn is_moved(&self, closure: BindingId, kept_limit: Option<ClosureKind>) -> bool {
        self.opaque.contains(&closure)
            || (kept_limit.is_some() && !self.function_pointers.contains(&closure))
    }

    pub(super) fn are_passed_in(&self, definition: &TypedDefinition) -> bool {
        self.handlers.callers.contains(&definition.binding)
    }
}
