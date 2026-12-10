use crate::types::ty::Type;

pub(in crate::types) trait OpenUnknowns {
    fn is_open(&self, value: &Type) -> bool;
}
