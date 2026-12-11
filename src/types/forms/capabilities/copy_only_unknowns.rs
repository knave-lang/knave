use crate::types::TypeVar;

pub(in crate::types) trait CopyOnlyUnknowns {
    fn allows_only_copy_values(&self, var: TypeVar) -> bool;
}
