use crate::types::typed::{
    TypedBlock, TypedBodyItem, TypedControl, TypedExpr, TypedExprKind, TypedLambda,
};

pub(super) struct HeldValue;

impl HeldValue {
    pub(super) fn of(expr: &TypedExpr) -> Option<&TypedExpr> {
        match &expr.kind {
            TypedExprKind::Control(TypedControl::Block(block)) => {
                expr.let_block_value().or_else(|| Self::of_body(block))
            }
            _ => None,
        }
    }

    pub(super) fn of_body(body: &TypedBlock) -> Option<&TypedExpr> {
        match body.items.as_slice() {
            [TypedBodyItem::Expr(value)] => Some(value),
            _ => None,
        }
    }

    pub(super) fn called_literal(callee: &TypedExpr) -> Option<&TypedLambda> {
        match &callee.kind {
            TypedExprKind::Fn(lambda) => Some(lambda),
            _ => Self::of(callee).and_then(Self::called_literal),
        }
    }
}
