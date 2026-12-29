use crate::types::{TypedExpr, TypedExprKind, TypedLeaf};

pub struct LetBlockLiteral;

impl LetBlockLiteral {
    pub fn of(expr: &TypedExpr) -> Option<&TypedExpr> {
        expr.let_block_value()
            .filter(|value| matches!(value.kind, TypedExprKind::Leaf(TypedLeaf::Literal(_))))
    }
}
