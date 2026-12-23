use super::ty::Type;
use crate::source::Span;

pub(super) struct KeyBorrow {
    pub(super) key: Type,
    pub(super) argument: Type,
    pub(super) span: Span,
}

impl KeyBorrow {
    pub(super) fn query(&self) -> &Type {
        self.argument.referent()
    }
}
