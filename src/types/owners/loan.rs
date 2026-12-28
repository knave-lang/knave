use super::called_body::CalledBody;
use super::temporary_scope::TemporaryScope;
use crate::types::{Borrow, Type, TypedArgument, TypedExpr, TypedExprKind};

pub enum Loan<'e> {
    Temporary(&'e TypedExpr),
    Operand(&'e TypedExpr, TemporaryScope),
    Place(&'e TypedExpr, TemporaryScope),
    Through(&'e TypedExpr),
    Copied {
        reference: &'e TypedExpr,
        value: &'e TypedExpr,
        scope: TemporaryScope,
    },
    Called(CalledBody<'e>),
}

impl<'e> Loan<'e> {
    pub fn of_argument(argument: &'e TypedArgument) -> Self {
        if Self::lends_temporary(argument) {
            Self::Temporary(&argument.value)
        } else if matches!(argument.borrow, Borrow::Shared | Borrow::Mutable) {
            Self::Place(&argument.value, TemporaryScope::Statement)
        } else {
            Self::Operand(&argument.value, TemporaryScope::Statement)
        }
    }

    fn lends_temporary(argument: &TypedArgument) -> bool {
        argument.borrow == Borrow::Shared
            && Self::is_temporary(&argument.value)
            && !Self::is_a_borrow_already(&argument.value.ty)
    }

    fn is_a_borrow_already(ty: &Type) -> bool {
        ty.is_reference() || ty.is_held_as_view()
    }

    pub fn is_temporary(value: &TypedExpr) -> bool {
        match &value.kind {
            TypedExprKind::Leaf(_) | TypedExprKind::Deref(_) => false,
            TypedExprKind::Borrow(..) => true,
            _ => !value.is_place(),
        }
    }
}
