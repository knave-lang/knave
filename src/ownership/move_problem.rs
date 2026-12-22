use crate::diagnostic::Diagnostic;
use crate::source::Span;

pub struct MoveProblem {
    pub diagnostic: Diagnostic,
    pub moved: Option<Span>,
}
