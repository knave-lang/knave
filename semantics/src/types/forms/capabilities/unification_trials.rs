use crate::source::Span;
use crate::types::ty::Type;

pub(in crate::types) trait UnificationTrials {
    fn could_unify(&self, left: &Type, right: &Type, span: Span) -> bool;
}
