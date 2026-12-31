use crate::types::{TypedBlock, TypedControl, TypedExpr, TypedExprKind, TypedMatch};

pub enum RepeatedTail<'t> {
    Branches(&'t TypedExpr, &'t TypedExpr, &'t TypedExpr),
    Block(&'t TypedBlock),
    Arms(&'t TypedMatch),
    Value,
}

impl<'t> RepeatedTail<'t> {
    pub fn of(tail: &'t TypedExpr) -> Self {
        match &tail.kind {
            TypedExprKind::Control(TypedControl::If(test, then, otherwise)) => {
                Self::Branches(test, then, otherwise)
            }
            TypedExprKind::Control(TypedControl::Block(block)) => Self::Block(block),
            TypedExprKind::Control(TypedControl::Match(matched)) => Self::Arms(matched),
            _ => Self::Value,
        }
    }
}
