use crate::core::BindingId;

#[derive(Clone, Copy)]
pub(in crate::types) struct CalleeParameter {
    pub function: BindingId,
    pub position: usize,
}
