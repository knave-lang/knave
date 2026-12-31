use crate::core::ReferenceKind;
use crate::types::fields::FieldPlace;
use crate::types::ty::Type;
use crate::types::typed::{Borrow, TypedArgument, TypedExpr, TypedExprKind, TypedLeaf};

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

    pub fn field_place(&self) -> Option<FieldPlace<'a>> {
        self.place.field_place()
    }

    pub fn local(&self) -> Option<&'a TypedExpr> {
        matches!(self.place.kind, TypedExprKind::Leaf(TypedLeaf::Local(_))).then_some(self.place)
    }

    fn borrows_owned(argument: &TypedArgument) -> bool {
        argument.borrow == Borrow::Mutable
            && argument.value.place_root().is_some()
            && !matches!(argument.value.ty, Type::Mut(..))
    }
}
