use crate::core::{BindingId, ReferenceKind};
use crate::source::Span;

#[derive(Clone, Debug)]
pub struct PendingModeCheck {
    pub callee: BindingId,
    pub position: usize,
    pub kind: ReferenceKind,
    pub span: Span,
}
