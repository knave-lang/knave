use rustc_hash::FxHashSet;

use super::closure_uses::ClosureUses;
use super::kept_passes::KeptPasses;
use super::names::ChangingFunctionNames;
use crate::core::BindingId;
use crate::types::{TypedDefinition, TypedExprKind, TypedModule, TypedProgram};

#[derive(Default)]
pub(super) struct CarriedClosures {
    parameters: FxHashSet<BindingId>,
    callers: FxHashSet<BindingId>,
    function_parameters: FxHashSet<BindingId>,
    function_pointers: FxHashSet<BindingId>,
}

impl CarriedClosures {
    pub(super) fn of(uses: &ClosureUses, inferred: impl Iterator<Item = BindingId>) -> Self {
        let parameters = if uses.callers().is_empty() {
            FxHashSet::default()
        } else {
            uses.carried_among(inferred)
        };
        Self {
            parameters,
            callers: uses.callers().clone(),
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
            ..self
        }
    }

    fn closures_that_functions_take(
        program: &TypedProgram,
        modules: &[TypedModule],
    ) -> FxHashSet<BindingId> {
        let mut methods = ChangingFunctionNames::impl_methods(program);
        methods.extend(ChangingFunctionNames::default_methods(program));
        (modules.iter())
            .flat_map(|module| &module.definitions)
            .filter(|definition| !methods.contains(&definition.binding))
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

    pub(super) fn is_function_pointer(&self, parameter: BindingId) -> bool {
        self.function_pointers.contains(&parameter)
    }

    pub(super) fn are_passed_in(&self, definition: &TypedDefinition) -> bool {
        self.callers.contains(&definition.binding)
    }
}
