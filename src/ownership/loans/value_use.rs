use crate::core::BindingId;
use crate::source::Span;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum UseRole {
    Direct,
    Enclosed,
}

pub struct ValueUse {
    pub binding: BindingId,
    pub role: UseRole,
    pub span: Span,
}
