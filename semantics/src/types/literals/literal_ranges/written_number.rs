use crate::reader::Number;
use crate::source::Span;
use crate::types::ty::Type;

pub struct WrittenNumber<'e> {
    pub number: &'e Number,
    pub ty: &'e Type,
    pub span: Span,
}
