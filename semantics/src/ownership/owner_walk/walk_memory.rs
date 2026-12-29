use std::cell::RefCell;
use std::rc::Rc;

use super::call_scope::{CallScope, ScopedValue};
use super::value_part::ValuePart;

#[derive(Default)]
pub(super) struct WalkMemory<'p> {
    calls: RefCell<Vec<(Rc<CallScope<'p>>, ValuePart)>>,
    bound_values: RefCell<Vec<ScopedValue<'p>>>,
}

impl<'p> WalkMemory<'p> {
    pub(super) fn includes_call(&self, entered: &CallScope<'p>, part: &ValuePart) -> bool {
        (self.calls.borrow().iter())
            .any(|(scope, read)| read == part && scope.is_same_call(entered))
    }

    pub(super) fn record_call(&self, entered: &Rc<CallScope<'p>>, part: &ValuePart) {
        (self.calls.borrow_mut()).push((Rc::clone(entered), part.clone()));
    }

    pub(super) fn includes_bound_value(&self, bound: &ScopedValue<'p>) -> bool {
        self.bound_values.borrow().contains(bound)
    }

    pub(super) fn record_bound_value(&self, bound: &ScopedValue<'p>) {
        self.bound_values.borrow_mut().push(bound.clone());
    }

    #[cfg(test)]
    pub(super) fn followed_locals(&self) -> usize {
        self.bound_values.borrow().len()
    }
}
