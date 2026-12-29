use super::ty::Type;
use super::written_parameters::WrittenExtent;

#[derive(Clone)]
pub(super) struct RecurTarget {
    pub(super) parameters: Vec<Type>,
    pub(super) written: Vec<WrittenExtent>,
    pub(super) result: Type,
}
