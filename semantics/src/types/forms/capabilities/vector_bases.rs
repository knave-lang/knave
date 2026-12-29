use crate::source::Span;

pub(in crate::types) trait VectorBases {
    fn is_vector_base(&self, span: Span) -> bool;
}
