use crate::types::typed::{TypedExpr, TypedExprKind, TypedLeaf};

pub struct BoundLiteral;

impl BoundLiteral {
    pub fn of(expr: &TypedExpr) -> Option<&TypedExpr> {
        expr.let_block_value()
            .filter(|value| matches!(value.kind, TypedExprKind::Leaf(TypedLeaf::Literal(_))))
    }

    pub fn or_itself(expr: &TypedExpr) -> &TypedExpr {
        Self::of(expr).unwrap_or(expr)
    }
}
