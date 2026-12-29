use crate::core::BindingId;

pub(in crate::types) trait ReportedErrors {
    fn follows_reported_error(&self, function: BindingId) -> bool;
}
