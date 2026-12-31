use crate::types::ty::Type;

pub(in crate::types) struct FunctionShape {
    pub(in crate::types) parameters: Vec<Type>,
    pub(in crate::types) result: Type,
}
