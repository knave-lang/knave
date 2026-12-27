use crate::types::typed::TypedExpr;

pub(in crate::types) trait ChangeNotes {
    fn note_mutable_borrow(&mut self);
    fn note_call(&mut self, callee: &TypedExpr);
}
