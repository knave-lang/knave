use std::cell::RefCell;

use crate::core::BindingId;
use crate::scope::ScopeSet;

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

    pub(in crate::scope) fn note(&self, used: LoggedUse) {
        self.used.borrow_mut().push(used);
    }
}
