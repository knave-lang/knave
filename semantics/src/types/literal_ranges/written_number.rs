use super::super::ty::Type;
use crate::reader::Number;
use crate::source::Span;

pub struct WrittenNumber<'e> {
    pub number: &'e Number,
    pub ty: &'e Type,
    pub span: Span,
}
