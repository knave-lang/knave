use super::ty::Type;
use super::typed::{Borrow, TypedArgument, TypedExpr, TypedExprKind};
use crate::core::{BindingId, ReferenceKind};

pub struct ChangedRoot;

impl ChangedRoot {
    pub fn of_argument(argument: &TypedArgument) -> Option<BindingId> {
        Self::of_argument_to(argument, None)
    }

    fn of_argument_to(argument: &TypedArgument, parameter: Option<&Type>) -> Option<BindingId> {
        Self::place_changed_by(argument, parameter)?.place_root()
    }

    pub fn place_changed_by<'e>(
        argument: &'e TypedArgument,
        parameter: Option<&Type>,
    ) -> Option<&'e TypedExpr> {
        Self::takes_mutably(argument, parameter).then(|| Self::loaned_place(&argument.value))
    }

    pub fn of_new_loan(argument: &TypedArgument) -> Option<BindingId> {
        Self::takes_new_loan(argument)
            .then(|| Self::loaned_place(&argument.value).place_root())
            .flatten()
    }

    pub fn reborrow_kind(parameter: Option<&Type>) -> ReferenceKind {
        match parameter {
            Some(Type::Ref(..)) => ReferenceKind::Shared,
            _ => ReferenceKind::Mutable,
        }
    }

    pub fn takes_mutably(argument: &TypedArgument, parameter: Option<&Type>) -> bool {
        Self::takes_new_loan(argument) || Self::takes_mutable_reborrow(argument, parameter)
    }

    pub fn of_mutable_reborrow(
        argument: &TypedArgument,
        parameter: Option<&Type>,
    ) -> Option<BindingId> {
        Self::takes_mutable_reborrow(argument, parameter)
            .then(|| argument.value.place_root())
            .flatten()
    }

    fn takes_new_loan(argument: &TypedArgument) -> bool {
        argument.borrow == Borrow::Mutable || Self::written_loan(&argument.value).is_some()
    }

    fn takes_mutable_reborrow(argument: &TypedArgument, parameter: Option<&Type>) -> bool {
        argument.borrow == Borrow::Reborrow
            && Self::reborrow_kind(parameter) == ReferenceKind::Mutable
    }

    fn loaned_place(expr: &TypedExpr) -> &TypedExpr {
        Self::written_loan(expr).unwrap_or(expr)
    }

    pub fn written_loan(expr: &TypedExpr) -> Option<&TypedExpr> {
        match &expr.kind {
            TypedExprKind::Borrow(ReferenceKind::Mutable, place) => Some(place),
            _ => None,
        }
    }
}
