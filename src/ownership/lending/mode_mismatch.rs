use crate::core::{BindingId, ReferenceKind};
use crate::diagnostic::Diagnostic;

pub struct ModeMismatch {
    pub parameter: BindingId,
    pub passed: ReferenceKind,
    pub diagnostic: Diagnostic,
}
