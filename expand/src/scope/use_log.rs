use std::cell::RefCell;

use crate::core::BindingId;

#[derive(Default)]
pub struct UseLog {
    used: RefCell<Vec<BindingId>>,
}

impl UseLog {
    pub fn take(&self) -> Vec<BindingId> {
        self.used.take()
    }

    pub(super) fn note(&self, binding: BindingId) {
        self.used.borrow_mut().push(binding);
    }
}
