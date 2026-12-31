use std::rc::Rc;

use crate::source::Span;

#[derive(Clone, Default)]
pub struct ReceivedForms {
    calls: Rc<[Span]>,
}

impl ReceivedForms {
    pub fn of_calls(calls: impl Iterator<Item = Span>) -> Self {
        Self {
            calls: calls.collect(),
        }
    }

    pub fn contain(&self, form: Span) -> bool {
        self.calls.iter().any(|call| call.contains(form))
    }
}
