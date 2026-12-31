use crate::types::owners::LetBlockLiteral;
use crate::types::{TypedExpr, TypedExprKind};

pub(super) struct BoundLiteral;

impl BoundLiteral {
    pub(super) fn of(expr: &TypedExpr) -> Option<&TypedExpr> {
        match &expr.kind {
            TypedExprKind::Control(_) => LetBlockLiteral::of(expr),
            _ => None,
        }
    }
}
