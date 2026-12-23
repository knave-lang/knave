use super::ty::Type;
use crate::core::BindingId;

#[derive(Clone)]
pub struct TypedConversion {
    pub enum_binding: BindingId,
    pub variant: usize,
    pub error: Type,
}
