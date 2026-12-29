use crate::types::ty::Type;

pub(in crate::types) trait SmallCopies {
    fn is_small_copy(&self, value: &Type) -> bool;
}
