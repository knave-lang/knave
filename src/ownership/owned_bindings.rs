use rustc_hash::FxHashSet;

use crate::core::BindingId;

pub(super) struct OwnedBindings<'a> {
    generic_results: &'a FxHashSet<BindingId>,
    owned: FxHashSet<BindingId>,
    makers: FxHashSet<BindingId>,
}

impl<'a> OwnedBindings<'a> {
    pub(super) fn new(generic_results: &'a FxHashSet<BindingId>) -> Self {
        Self {
            generic_results,
            owned: FxHashSet::default(),
            makers: FxHashSet::default(),
        }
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

    pub(super) fn has_generic_result(&self, function: BindingId) -> bool {
        self.generic_results.contains(&function)
    }
}
