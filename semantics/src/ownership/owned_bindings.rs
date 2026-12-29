use rustc_hash::FxHashSet;

use super::closure_results::ClosureResults;
use crate::core::BindingId;

pub(super) struct OwnedBindings<'a> {
    results: ClosureResults<'a>,
    owned: FxHashSet<BindingId>,
    makers: FxHashSet<BindingId>,
}

impl<'a> OwnedBindings<'a> {
    pub(super) fn new(results: ClosureResults<'a>) -> Self {
        Self {
            results,
            owned: FxHashSet::default(),
            makers: FxHashSet::default(),
        }
    }

    pub(super) fn owning(mut self, bindings: impl Iterator<Item = BindingId>) -> Self {
        self.owned.extend(bindings);
        self
    }

    pub(super) fn results(&self) -> ClosureResults<'a> {
        self.results
    }

    pub(super) fn record_owned(&mut self, binding: BindingId) {
        self.owned.insert(binding);
    }

    pub(super) fn is_owned(&self, binding: BindingId) -> bool {
        self.owned.contains(&binding)
    }

    pub(super) fn record_maker(&mut self, binding: BindingId) {
        self.makers.insert(binding);
    }

    pub(super) fn is_maker(&self, binding: BindingId) -> bool {
        self.makers.contains(&binding)
    }
}
