use crate::core::{BindingId, PrimitiveType};

#[derive(Clone, Copy)]
pub struct DefaultedResult {
    pub function: BindingId,
    pub default: PrimitiveType,
}
