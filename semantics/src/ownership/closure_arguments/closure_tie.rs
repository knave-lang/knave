use crate::core::BindingId;
use crate::source::Span;

pub struct ClosureTie {
    pub function: BindingId,
    pub parameter: Span,
    pub lifetime: TiedLifetime,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TiedLifetime {
    Enclosing,
    EveryCaller,
}
