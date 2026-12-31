use crate::types::signatures::WrittenExtent;
use crate::types::ty::Type;

#[derive(Clone)]
pub(in crate::types) struct RecurTarget {
    pub(in crate::types) parameters: Vec<Type>,
    pub(in crate::types) written: Vec<WrittenExtent>,
    pub(in crate::types) result: Type,
}
