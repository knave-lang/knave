use crate::core::Literal;
use crate::reader::NumberValue;
use crate::types::literal_fit::LiteralFit;
use crate::types::open_literals::LiteralKind;
use crate::types::ty::{GenericId, Type};

#[derive(Clone, Copy)]
pub(in crate::types) struct OpenNumber<'a> {
    generic: GenericId,
    value: &'a NumberValue,
    is_matched: bool,
}

impl<'a> OpenNumber<'a> {
    pub(in crate::types) fn of(literal: &'a Literal, ty: &Type) -> Option<Self> {
        match (literal, ty) {
            (Literal::Number(number), Type::Generic(generic)) => Some(Self {
                generic: *generic,
                value: number.value(),
                is_matched: false,
            }),
            _ => None,
        }
    }

    pub(in crate::types) fn matched(self) -> Self {
        Self {
            is_matched: true,
            ..self
        }
    }

    pub(in crate::types) fn is_matched(&self) -> bool {
        self.is_matched
    }

    pub(in crate::types) fn generic(&self) -> GenericId {
        self.generic
    }

    pub(in crate::types) fn kind(&self) -> LiteralKind {
        LiteralKind::of(self.value)
    }

    pub(in crate::types) fn fits(&self, ty: &Type) -> bool {
        LiteralFit::fits(self.value, ty)
    }
}
