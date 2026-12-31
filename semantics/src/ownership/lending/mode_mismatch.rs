use crate::core::BindingId;
use crate::diagnostic::Diagnostic;

pub struct ModeMismatch {
    pub parameter: BindingId,
    pub diagnostic: Diagnostic,
}
