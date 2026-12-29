use std::cell::RefCell;

use super::ScopeSet;
use crate::core::BindingId;

#[derive(Default)]
pub struct UseLog {
    used: RefCell<Vec<LoggedUse>>,
}

#[derive(Clone, PartialEq, Eq, Hash)]
pub struct LoggedUse {
    pub binding: BindingId,
    pub bound_in: ScopeSet,
}

impl UseLog {
    pub fn take(&self) -> Vec<LoggedUse> {
        self.used.take()
    }

    pub(super) fn note(&self, used: LoggedUse) {
        self.used.borrow_mut().push(used);
    }
}
