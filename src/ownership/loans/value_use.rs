use super::taken_loans::TakenLoans;
use crate::core::BindingId;
use crate::source::Span;

#[derive(Clone, Copy)]
pub struct ValueUse {
    pub binding: BindingId,
    pub taken: TakenLoans,
    pub span: Span,
}

impl ValueUse {
    pub fn of_whole(binding: BindingId, span: Span) -> Self {
        Self {
            binding,
            taken: TakenLoans::ALL,
            span,
        }
    }
}
