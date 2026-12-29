use crate::types::ty::Type;

pub(in crate::types) trait CopyValues {
    fn holds_copy_value(&self, value: &Type) -> bool;
}
