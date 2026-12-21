use super::ty::{Bound, Type, TypeVar};
use crate::source::Span;

pub struct PendingReceiver {
    pub receiver: TypeVar,
    pub bounds: Vec<Bound>,
    pub reference: Type,
    pub span: Span,
}
