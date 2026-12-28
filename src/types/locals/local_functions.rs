use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::types::written_parameters::WrittenExtent;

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

    pub(in crate::types) fn written(&self, binding: BindingId) -> WrittenExtent {
        if self.written.contains(&binding) {
            WrittenExtent::Whole
        } else {
            WrittenExtent::Nowhere
        }
    }
}
