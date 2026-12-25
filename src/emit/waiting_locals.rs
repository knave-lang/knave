use rustc_hash::FxHashMap;

use super::computed_sources::ComputedSources;
use super::instantiation::Instantiation;
use crate::core::BindingId;
use crate::source::Span;

#[derive(Default)]
pub(super) struct WaitingLocals {
    instantiations: FxHashMap<BindingId, Vec<Instantiation>>,
    sources: FxHashMap<BindingId, ComputedSources>,
    operations: FxHashMap<Span, ComputedSources>,
}

impl WaitingLocals {
    pub(super) fn wait(&mut self, local: BindingId, instantiation: Instantiation) {
        self.instantiations
            .entry(local)
            .or_default()
            .push(instantiation);
    }

    pub(super) fn instantiations_of(&self, local: BindingId) -> Vec<Instantiation> {
        self.instantiations.get(&local).cloned().unwrap_or_default()
    }

    pub(super) fn derive(&mut self, local: BindingId, sources: ComputedSources) {
        self.sources.insert(local, sources);
    }

    pub(super) fn sources_of(&self, local: BindingId) -> Option<&ComputedSources> {
        self.sources.get(&local)
    }

    pub(super) fn derive_operation(&mut self, operation: Span, sources: ComputedSources) {
        let earlier = self.operations.remove(&operation).unwrap_or_default();
        self.operations.insert(operation, earlier.joined(sources));
    }

    pub(super) fn sources_of_operation(&self, operation: Span) -> Option<&ComputedSources> {
        self.operations.get(&operation)
    }
}
