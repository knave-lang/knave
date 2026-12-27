use crate::core::BindingId;
use crate::source::Span;

#[derive(Clone, Copy)]
pub(super) struct ValueUse {
    pub user: BindingId,
    pub used: BindingId,
    pub span: Span,
}
