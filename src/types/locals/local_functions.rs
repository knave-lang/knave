use rustc_hash::FxHashSet;

use crate::core::BindingId;

#[derive(Default)]
pub(in crate::types) struct LocalFunctions {
    borrowed: FxHashSet<BindingId>,
    written: FxHashSet<BindingId>,
}

impl LocalFunctions {
    pub(in crate::types) fn mark_borrowed(&mut self, binding: BindingId) {
        self.borrowed.insert(binding);
    }

    pub(in crate::types) fn is_borrowed(&self, binding: BindingId) -> bool {
        self.borrowed.contains(&binding)
    }

    pub(in crate::types) fn mark_written(&mut self, binding: BindingId) {
        self.written.insert(binding);
    }

    pub(in crate::types) fn is_written(&self, binding: BindingId) -> bool {
        self.written.contains(&binding)
    }
}
