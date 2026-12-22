use rustc_hash::FxHashSet;

use super::kept_passes::KeptPasses;
use crate::core::BindingId;
use crate::types::TypedDefinition;

#[derive(Default)]
pub(super) struct CarriedClosures {
    parameters: FxHashSet<BindingId>,
    callers: FxHashSet<BindingId>,
    function_parameters: FxHashSet<BindingId>,
}

impl CarriedClosures {
    pub(super) fn new(parameters: FxHashSet<BindingId>, callers: FxHashSet<BindingId>) -> Self {
        Self {
            parameters,
            callers,
            ..Self::default()
        }
    }

    pub(super) fn among(self, function_parameters: FxHashSet<BindingId>) -> Self {
        Self {
            function_parameters,
            ..self
        }
    }

    pub(super) fn kept_passes<'p>(&self, parameters: &'p [BindingId]) -> KeptPasses<'p> {
        if (parameters.iter()).any(|parameter| self.function_parameters.contains(parameter)) {
            KeptPasses::OfAnyKind
        } else {
            KeptPasses::LimitedFor(parameters)
        }
    }

    pub(super) fn contains(&self, parameter: BindingId) -> bool {
        self.parameters.contains(&parameter)
    }

    pub(super) fn are_passed_in(&self, definition: &TypedDefinition) -> bool {
        self.callers.contains(&definition.binding)
    }
}
