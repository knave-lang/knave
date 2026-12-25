use crate::types::ty::Type;

pub(in crate::types) trait PendingBorrows {
    fn pending_referent(&self, value: &Type) -> Option<Type>;
}
