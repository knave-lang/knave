use super::ty::Type;
use crate::core::BindingId;

#[derive(Clone, Debug)]
pub struct WrappedFunction {
    pub binding: BindingId,
    pub ty: Type,
}
