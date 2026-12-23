use crate::core::Literal;
use crate::reader::NumberValue;
use crate::source::Span;
use crate::types::literal_fit::LiteralFit;
use crate::types::open_literals::LiteralKind;
use crate::types::ty::{GenericId, Type};

#[derive(Clone, Copy)]
pub(in crate::types) struct OpenNumber<'a> {
    generic: GenericId,
    value: &'a NumberValue,
    span: Span,
}

impl<'a> OpenNumber<'a> {
    pub(in crate::types) fn of(literal: &'a Literal, ty: &Type, span: Span) -> Option<Self> {
        match (literal, ty) {
            (Literal::Number(number), Type::Generic(generic)) => Some(Self {
                generic: *generic,
                value: number.value(),
                span,
            }),
            _ => None,
        }
    }

    pub(in crate::types) fn generic(&self) -> GenericId {
        self.generic
    }

    pub(in crate::types) fn kind(&self) -> LiteralKind {
        LiteralKind::of(self.value)
    }

    pub(in crate::types) fn span(&self) -> Span {
        self.span
    }

    pub(in crate::types) fn fits(&self, ty: &Type) -> bool {
        LiteralFit::fits(self.value, ty)
    }
}
