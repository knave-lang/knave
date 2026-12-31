use crate::source::Span;
use crate::types::collections::Collection;
use crate::types::ty::Type;

pub(in crate::types) trait KeyBorrows {
    fn require_key_borrow(&mut self, map: &Collection, argument: &Type, span: Span);
}
