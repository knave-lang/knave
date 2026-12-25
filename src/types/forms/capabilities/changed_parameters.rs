use crate::core::BindingId;

pub(in crate::types) trait ChangedParameters {
    fn changes_parameter_at(&self, function: BindingId, position: usize) -> bool;
}
