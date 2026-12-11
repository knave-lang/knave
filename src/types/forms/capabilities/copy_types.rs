use crate::types::ty::Type;

pub(in crate::types) trait CopyTypes {
    fn is_copy(&self, ty: &Type) -> bool;
}
