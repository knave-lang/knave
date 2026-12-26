use std::cell::RefCell;

use rustc_hash::FxHashMap;

use crate::core::BindingId;

#[derive(Default)]
pub struct ConstantAnswers {
    settled: RefCell<FxHashMap<BindingId, bool>>,
}

impl ConstantAnswers {
    pub(super) fn answer(&self, binding: BindingId) -> Option<bool> {
        self.settled.borrow().get(&binding).copied()
    }

    pub(super) fn settle_as_const(&self, binding: BindingId) {
        self.settled.borrow_mut().insert(binding, true);
    }

    pub(super) fn settle_as_not_const(&self, binding: BindingId) {
        self.settled.borrow_mut().insert(binding, false);
    }
}
