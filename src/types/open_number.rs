use super::literal_fit::LiteralFit;
use super::ty::{GenericId, Type};
use super::unifier::LiteralKind;
use crate::core::Literal;
use crate::reader::NumberValue;

#[derive(Clone, Copy)]
pub(super) struct OpenNumber<'a> {
    generic: GenericId,
    value: &'a NumberValue,
}

impl<'a> OpenNumber<'a> {
    pub(super) fn of(literal: &'a Literal, ty: &Type) -> Option<Self> {
        match (literal, ty) {
            (Literal::Number(number), Type::Generic(generic)) => Some(Self {
                generic: *generic,
                value: number.value(),
            }),
            _ => None,
        }
    }

    pub(super) fn generic(&self) -> GenericId {
        self.generic
    }

    pub(super) fn kind(&self) -> LiteralKind {
        LiteralKind::of(self.value)
    }

    pub(super) fn fits(&self, ty: &Type) -> bool {
        LiteralFit::fits(self.value, ty)
    }
}
