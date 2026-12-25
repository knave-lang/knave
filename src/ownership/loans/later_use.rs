use crate::source::Span;

#[derive(Clone, Copy)]
pub enum LaterUse {
    Read(Span),
    Dropped,
}
