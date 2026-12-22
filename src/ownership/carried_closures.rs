use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::types::TypedDefinition;

#[derive(Default)]
pub(super) struct CarriedClosures {
    parameters: FxHashSet<BindingId>,
    callers: FxHashSet<BindingId>,
}

impl CarriedClosures {
    pub(super) fn new(parameters: FxHashSet<BindingId>, callers: FxHashSet<BindingId>) -> Self {
        Self {
            parameters,
            callers,
        }
    }

    pub(super) fn contains(&self, parameter: BindingId) -> bool {
        self.parameters.contains(&parameter)
    }

    pub(super) fn are_passed_in(&self, definition: &TypedDefinition) -> bool {
        self.callers.contains(&definition.binding)
    }
}
