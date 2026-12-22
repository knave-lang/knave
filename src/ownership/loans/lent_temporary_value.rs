use crate::source::Span;

#[derive(Clone, Copy)]
pub struct LentTemporaryValue {
    pub built: Span,
    pub borrower: Span,
    pub result_is_a_reference: bool,
}
