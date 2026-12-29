use crate::core::BindingId;

#[derive(Clone, Copy)]
pub(in crate::types) struct ParameterSlot {
    pub function: BindingId,
    pub position: usize,
}
