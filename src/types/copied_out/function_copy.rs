use crate::types::ty::Type;
use crate::types::typed::{TypedExpr, TypedExprKind};

pub struct FunctionCopy;

impl FunctionCopy {
    pub(super) fn called_binder(callee: &TypedExpr) -> &TypedExpr {
        match &callee.kind {
            TypedExprKind::Deref(binder) if Self::borrows_function(&binder.ty) => binder,
            _ => callee,
        }
    }

    pub fn borrows_function(ty: &Type) -> bool {
        ty.is_reference() && matches!(ty.referent(), Type::Function(..))
    }

    pub(in crate::types) fn of(binder: TypedExpr) -> TypedExpr {
        TypedExpr {
            ty: binder.ty.referent().clone(),
            span: binder.span,
            kind: TypedExprKind::Deref(Box::new(binder)),
        }
    }
}
