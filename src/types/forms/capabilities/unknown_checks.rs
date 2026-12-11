use crate::types::ty::Type;

pub(in crate::types) trait UnknownChecks {
    fn is_unsolved(&self, value: &Type) -> bool;
}
