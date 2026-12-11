use crate::core::BindingId;

pub(in crate::types) trait CopyDemands {
    fn demands_copy(&self, binding: BindingId) -> bool;
}
