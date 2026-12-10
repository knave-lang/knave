use super::ty::Type;

#[derive(Clone)]
pub(super) struct TryTarget {
    pub(super) returns: Type,
}
