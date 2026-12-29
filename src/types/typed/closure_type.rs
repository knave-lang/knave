use crate::core::BindingId;
use crate::types::ty::Type;

#[derive(Clone, Debug)]
pub struct ClosureType {
    pub definition: BindingId,
    pub ty: Type,
}
