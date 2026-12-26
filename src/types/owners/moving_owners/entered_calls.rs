use std::cell::{Cell, RefCell};
use std::rc::Rc;

use super::call_scope::{CallScope, ScopedValue};

#[derive(Default)]
pub(super) struct EnteredCalls<'p> {
    entered: RefCell<Vec<(ScopedValue<'p>, Vec<Rc<CallScope<'p>>>)>>,
    followed: Cell<usize>,
}

impl<'p> EnteredCalls<'p> {
    pub(super) const MAXIMUM_FOLLOWED: usize = 1000;

    pub(super) fn by_call(
        &self,
        call: &ScopedValue<'p>,
        enter: impl FnOnce() -> Vec<Rc<CallScope<'p>>>,
    ) -> Vec<Rc<CallScope<'p>>> {
        if let Some(entered) = self.known(call) {
            return entered;
        }
        let entered = enter();
        (self.entered.borrow_mut()).push((call.clone(), entered.clone()));
        entered
    }

    fn known(&self, call: &ScopedValue<'p>) -> Option<Vec<Rc<CallScope<'p>>>> {
        (self.entered.borrow().iter())
            .find(|(known, _)| known == call)
            .map(|(_, entered)| entered.clone())
    }

    pub(super) fn are_exhausted(&self) -> bool {
        self.followed.get() == Self::MAXIMUM_FOLLOWED
    }

    pub(super) fn count_followed(&self) {
        self.followed.set(self.followed.get() + 1);
    }

    #[cfg(test)]
    pub(super) fn followed(&self) -> usize {
        self.followed.get()
    }
}
