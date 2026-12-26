use super::ArithmeticFailure;
use super::IntegerType;
use crate::source::Span;

pub(super) struct ConstantFailure {
    pub operation: Span,
    pub ty: IntegerType,
    pub cause: ArithmeticFailure,
}
