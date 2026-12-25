use crate::source::Span;
use crate::types::{TypedBlock, TypedExpr};

#[derive(Clone, Copy)]
pub(super) enum TypedPart<'e> {
    Value(&'e TypedExpr),
    Operand(&'e TypedExpr, Span),
    Body(&'e TypedBlock),
}

impl TypedPart<'_> {
    pub(super) fn operand_of(self, operation: Span) -> Self {
        match self {
            Self::Value(value) => Self::Operand(value, operation),
            part => part,
        }
    }
}
