use crate::core::BindingId;
use crate::source::Span;

#[derive(Clone, Debug, Default)]
pub struct ClosureFacts {
    pub moved_captures: Vec<(BindingId, Span)>,
    pub changed_capture: Option<(BindingId, Span)>,
    pub returned: bool,
    pub copied_captures: Vec<BindingId>,
    pub result_captures: Vec<BindingId>,
}

impl ClosureFacts {
    pub fn first_moved_capture(&self) -> Option<(BindingId, Span)> {
        self.moved_captures.first().copied()
    }
}
