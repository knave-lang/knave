use std::cell::RefCell;
use std::rc::Rc;

use super::call_scope::{CallScope, ScopedClosure};
use super::value_part::ValuePart;

#[derive(Default)]
pub(super) struct FollowedCalls<'p> {
    calls: RefCell<Vec<FollowedCall<'p>>>,
}

struct FollowedCall<'p> {
    scope: Rc<CallScope<'p>>,
    part: ValuePart,
    yielded: Vec<ScopedClosure<'p>>,
}

impl<'p> FollowedCalls<'p> {
    pub(super) fn yielded_by(
        &self,
        scope: &CallScope<'p>,
        part: &ValuePart,
    ) -> Option<Vec<ScopedClosure<'p>>> {
        (self.calls.borrow().iter())
            .find(|call| call.part == *part && call.scope.is_same_call(scope))
            .map(|call| call.yielded.clone())
    }

    pub(super) fn record(
        &self,
        scope: Rc<CallScope<'p>>,
        part: ValuePart,
        yielded: Vec<ScopedClosure<'p>>,
    ) {
        self.calls.borrow_mut().push(FollowedCall {
            scope,
            part,
            yielded,
        });
    }

    #[cfg(test)]
    pub(super) fn count(&self) -> usize {
        self.calls.borrow().len()
    }
}
