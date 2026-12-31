use super::signatures::WrittenExtent;
use super::ty::Type;

#[derive(Clone)]
pub(super) struct RecurTarget {
    pub(super) parameters: Vec<Type>,
    pub(super) written: Vec<WrittenExtent>,
    pub(super) result: Type,
}
