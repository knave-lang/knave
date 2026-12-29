use crate::core::BindingId;
use crate::source::Span;

#[derive(Clone, Copy)]
pub struct ValueUse {
    pub binding: BindingId,
    pub span: Span,
    pub is_receipt: bool,
}

impl ValueUse {
    pub fn read(binding: BindingId, span: Span) -> Self {
        Self {
            binding,
            span,
            is_receipt: false,
        }
    }

    pub fn receipt(binding: BindingId, span: Span) -> Self {
        Self {
            is_receipt: true,
            ..Self::read(binding, span)
        }
    }
}
