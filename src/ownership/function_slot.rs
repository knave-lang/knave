use super::problems::FunctionStorage;
use crate::source::Span;

#[derive(Clone)]
pub(super) struct FunctionSlot {
    pub(super) storage: FunctionStorage,
    pub(super) declared: Span,
}
