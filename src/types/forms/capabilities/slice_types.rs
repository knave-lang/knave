use crate::core::BindingId;

pub(in crate::types) trait SliceTypes {
    fn is_slice(&self, binding: BindingId) -> bool;
}
