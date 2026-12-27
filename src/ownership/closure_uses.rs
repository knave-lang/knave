use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::types::TypedDefinition;

pub(super) struct ClosurePass {
    passed: BindingId,
    target: Option<BindingId>,
}

impl ClosurePass {
    pub(super) fn between_parameters(&self) -> Option<(BindingId, BindingId)> {
        self.target.map(|target| (self.passed, target))
    }
}

#[derive(Default)]
pub(super) struct ClosureUses {
    called: FxHashSet<BindingId>,
    passes: Vec<ClosurePass>,
    handlers: ClosureHandlers,
}

#[derive(Clone, Default)]
pub(super) struct ClosureHandlers {
    pub callers: FxHashSet<BindingId>,
    pub callers_of_makers: FxHashSet<BindingId>,
}

impl ClosureUses {
    pub(super) fn record_call(&mut self, called: BindingId) {
        self.called.insert(called);
    }

    pub(super) fn record_pass(&mut self, passed: BindingId, target: Option<BindingId>) {
        self.passes.push(ClosurePass { passed, target });
    }

    pub(super) fn record_caller(&mut self, definition: &TypedDefinition) {
        self.handlers.callers.insert(definition.binding);
    }

    pub(super) fn record_caller_of_a_maker(&mut self, definition: &TypedDefinition) {
        self.handlers.callers_of_makers.insert(definition.binding);
    }

    pub(super) fn passes(&self) -> &[ClosurePass] {
        &self.passes
    }

    pub(super) fn handlers(&self) -> &ClosureHandlers {
        &self.handlers
    }

    pub(super) fn carried_among(
        &self,
        parameters: impl Iterator<Item = BindingId>,
    ) -> FxHashSet<BindingId> {
        let mut carried: FxHashSet<BindingId> = parameters
            .filter(|parameter| !self.called.contains(parameter))
            .collect();
        while let Some(passed) = self.passed_out_of(&carried) {
            carried.remove(&passed);
        }
        carried
    }

    fn passed_out_of(&self, carried: &FxHashSet<BindingId>) -> Option<BindingId> {
        (self.passes.iter())
            .find(|pass| {
                carried.contains(&pass.passed)
                    && pass.target.is_none_or(|target| !carried.contains(&target))
            })
            .map(|pass| pass.passed)
    }
}
