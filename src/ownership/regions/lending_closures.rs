use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::types::Parameterized;

#[derive(Default)]
pub struct LendingClosures {
    parameters: FxHashSet<BindingId>,
    meeting: FxHashSet<BindingId>,
    definitions: Vec<BindingId>,
}

impl LendingClosures {
    pub(super) fn add(&mut self, definition: BindingId, parameters: &FxHashSet<BindingId>) {
        if parameters.is_empty() {
            return;
        }
        self.parameters.extend(parameters);
        if self.definitions.last() != Some(&definition) {
            self.definitions.push(definition);
        }
    }

    pub(super) fn add_meeting(&mut self, definition: BindingId, parameters: &FxHashSet<BindingId>) {
        self.add(definition, parameters);
        self.meeting.extend(parameters);
    }

    pub fn may_tie(&self, closure: &impl Parameterized) -> bool {
        closure
            .parameter_bindings()
            .any(|parameter| self.parameters.contains(&parameter) && !self.meet(parameter))
    }

    pub fn meet(&self, parameter: BindingId) -> bool {
        self.meeting.contains(&parameter)
    }

    pub fn definitions(&self) -> &[BindingId] {
        &self.definitions
    }

    pub fn parameters(&self) -> &FxHashSet<BindingId> {
        &self.parameters
    }

    pub fn parameters_of(&self, closure: &impl Parameterized) -> FxHashSet<BindingId> {
        closure
            .parameter_bindings()
            .filter(|parameter| self.parameters.contains(parameter))
            .collect()
    }
}
