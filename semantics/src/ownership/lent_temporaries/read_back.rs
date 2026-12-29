use crate::types::{TypedExpr, TypedExprKind};

pub(super) struct ReadBack;

impl ReadBack {
    pub(super) fn of(reference: &TypedExpr) -> Option<&TypedExpr> {
        let TypedExprKind::Deref(borrow) = &reference.kind else {
            return None;
        };
        match &borrow.kind {
            TypedExprKind::Borrow(_, value) if value.ty == reference.ty => Some(value),
            _ => None,
        }
    }
}
