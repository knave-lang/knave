use crate::core::BindingId;
use crate::types::{TypedExpr, TypedExprKind, TypedLeaf};

pub struct MentionedLocals;

impl MentionedLocals {
    pub fn of(expr: &TypedExpr) -> Vec<(BindingId, &TypedExpr)> {
        if let TypedExprKind::Leaf(TypedLeaf::Local(binding)) = &expr.kind {
            return vec![(*binding, expr)];
        }
        (expr.children().into_iter()).flat_map(Self::of).collect()
    }
}
