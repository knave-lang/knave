use crate::source::Span;

#[derive(Clone, Copy)]
pub struct LentTemporaryValue {
    pub built: Span,
    pub borrower: TemporaryBorrower,
}

#[derive(Clone, Copy)]
pub enum TemporaryBorrower {
    Reference(Span),
    Holder(Span),
    Item(Span),
    WrittenRef,
}
