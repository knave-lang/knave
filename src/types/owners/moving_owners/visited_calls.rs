use std::cell::RefCell;
use std::rc::Rc;

use super::call_scope::CallScope;
use super::value_part::ValuePart;

#[derive(Default)]
pub(super) struct VisitedCalls<'p> {
    calls: RefCell<Vec<(Rc<CallScope<'p>>, ValuePart)>>,
}

impl<'p> VisitedCalls<'p> {
    pub(super) fn include(&self, entered: &CallScope<'p>, part: &ValuePart) -> bool {
        (self.calls.borrow().iter())
            .any(|(scope, read)| read == part && scope.is_same_call(entered))
    }

    pub(super) fn record(&self, entered: &Rc<CallScope<'p>>, part: &ValuePart) {
        (self.calls.borrow_mut()).push((Rc::clone(entered), part.clone()));
    }
}
