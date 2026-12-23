use super::ty::{GenericId, Type};
use crate::core::Literal;
use crate::reader::NumberValue;

#[derive(Clone, Copy)]
pub(super) struct OpenNumber<'a> {
    pub(super) generic: GenericId,
    pub(super) value: &'a NumberValue,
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
}
