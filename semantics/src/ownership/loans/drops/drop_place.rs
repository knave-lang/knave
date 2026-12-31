use crate::source::Span;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DropPlace {
    EndOfScope,
    Recur(Span),
    Assignment(Span),
    Stop(Span),
}
