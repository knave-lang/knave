use crate::source::Span;
use crate::types::ty::Type;

pub(in crate::types) trait TypeCoercions {
    fn coerces(&mut self, expected: &Type, found: &Type, span: Span) -> bool;
}
