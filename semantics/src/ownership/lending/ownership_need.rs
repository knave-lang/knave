use crate::core::BindingId;
use crate::diagnostic::Diagnostic;

pub struct OwnershipNeed {
    pub parameter: Option<BindingId>,
    pub diagnostic: Diagnostic,
}
