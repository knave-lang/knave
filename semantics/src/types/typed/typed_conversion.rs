use crate::core::BindingId;
use crate::types::ty::Type;

#[derive(Clone)]
pub struct TypedConversion {
    pub enum_binding: BindingId,
    pub variant: usize,
    pub error: Type,
}
