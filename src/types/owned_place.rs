use super::fields::FieldPlace;
use super::ty::Type;
use super::typed::{Borrow, TypedArgument, TypedExpr, TypedExprKind};
use crate::core::{AutoborrowedReceiver, ParsedTemplate, ReferenceKind};

pub struct OwnedPlace<'a> {
    place: &'a TypedExpr,
}

impl<'a> OwnedPlace<'a> {
    pub fn of(argument: &'a TypedArgument) -> Option<Self> {
        match &argument.value.kind {
            TypedExprKind::Borrow(ReferenceKind::Mutable, place)
                if place.is_place() && !place.ty.is_reference() =>
            {
                Some(Self { place })
            }
            _ if Self::borrows_owned(argument) => Some(Self {
                place: &argument.value,
            }),
            _ => None,
        }
    }

    pub fn is_dereferenced_by(
        template: &ParsedTemplate,
        position: usize,
        argument: &TypedArgument,
    ) -> bool {
        OwnedPlace::of(argument).is_some()
            && template.dereferences(position)
            && !Self::is_reached_into_by(template, position)
    }

    fn is_reached_into_by(template: &ParsedTemplate, position: usize) -> bool {
        template.indexes(position) || AutoborrowedReceiver::of(template).is(position)
    }

    pub fn field_place(&self) -> Option<FieldPlace<'a>> {
        self.place.field_place()
    }

    fn borrows_owned(argument: &TypedArgument) -> bool {
        argument.borrow == Borrow::Mutable
            && argument.value.place_root().is_some()
            && !matches!(argument.value.ty, Type::Mut(..))
    }
}
