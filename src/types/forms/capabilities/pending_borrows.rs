use crate::types::ty::Type;

pub(in crate::types) trait PendingBorrows {
    fn pending_referent(&self, value: &Type) -> Option<Type>;
    fn note_changed_field(&mut self, changed: &Type);
}
