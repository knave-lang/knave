use super::ty::Type;
use super::typed::{Borrow, TypedArgument, TypedExpr, TypedExprKind};
use crate::core::{BindingId, ReferenceKind};

pub struct ChangedRoot;

impl ChangedRoot {
    pub fn of_argument(argument: &TypedArgument) -> Option<BindingId> {
        Self::of_argument_to(argument, None)
    }

    pub fn of_argument_to(argument: &TypedArgument, parameter: Option<&Type>) -> Option<BindingId> {
        let passed_mutably = Self::lends_mutably(argument, parameter);
        Self::of_borrow(&argument.value).or_else(|| {
            passed_mutably
                .then(|| argument.value.place_root())
                .flatten()
        })
    }

    pub fn of_borrow(expr: &TypedExpr) -> Option<BindingId> {
        match &expr.kind {
            TypedExprKind::Borrow(ReferenceKind::Mutable, place) => place.place_root(),
            _ => None,
        }
    }

    pub fn reborrow_kind(parameter: Option<&Type>) -> ReferenceKind {
        match parameter {
            Some(Type::Ref(..)) => ReferenceKind::Shared,
            _ => ReferenceKind::Mutable,
        }
    }

    pub fn lends_mutably(argument: &TypedArgument, parameter: Option<&Type>) -> bool {
        match argument.borrow {
            Borrow::Mutable => true,
            Borrow::Reborrow => Self::reborrow_kind(parameter) == ReferenceKind::Mutable,
            _ => false,
        }
    }
}
