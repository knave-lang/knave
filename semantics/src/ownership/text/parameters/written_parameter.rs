use crate::source::Span;
use crate::types::TypedBinder;

pub struct WrittenParameter<'p> {
    pub function: &'p str,
    pub binder: &'p TypedBinder,
    pub written_in: Span,
}
