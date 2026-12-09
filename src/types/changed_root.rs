use super::ty::Type;
use super::typed::{Borrow, TypedArgument, TypedExpr, TypedExprKind};
use crate::core::{BindingId, ReferenceKind};

pub struct ChangedRoot;

impl ChangedRoot {
    pub fn of_argument(argument: &TypedArgument) -> Option<BindingId> {
        Self::of_argument_to(argument, None)
    }

    pub fn of_argument_to(argument: &TypedArgument, parameter: Option<&Type>) -> Option<BindingId> {
        Self::of_new_loan(argument).or_else(|| Self::of_mutable_reborrow(argument, parameter))
    }

    pub fn of_new_loan(argument: &TypedArgument) -> Option<BindingId> {
        Self::takes_new_loan(argument)
            .then(|| Self::loaned_place(&argument.value).place_root())
            .flatten()
    }

    pub fn takes_new_loan(argument: &TypedArgument) -> bool {
        argument.borrow == Borrow::Mutable || Self::written_loan(&argument.value).is_some()
    }

    pub fn of_borrow(expr: &TypedExpr) -> Option<BindingId> {
        Self::written_loan(expr)?.place_root()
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

    fn of_mutable_reborrow(
        argument: &TypedArgument,
        parameter: Option<&Type>,
    ) -> Option<BindingId> {
        (argument.borrow == Borrow::Reborrow && Self::lends_mutably(argument, parameter))
            .then(|| argument.value.place_root())
            .flatten()
    }

    fn loaned_place(expr: &TypedExpr) -> &TypedExpr {
        Self::written_loan(expr).unwrap_or(expr)
    }

    fn written_loan(expr: &TypedExpr) -> Option<&TypedExpr> {
        match &expr.kind {
            TypedExprKind::Borrow(ReferenceKind::Mutable, place) => Some(place),
            _ => None,
        }
    }
}
