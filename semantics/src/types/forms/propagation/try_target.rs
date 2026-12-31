use crate::types::ty::Type;

#[derive(Clone)]
pub(in crate::types) struct TryTarget {
    pub(in crate::types) returns: Type,
}
