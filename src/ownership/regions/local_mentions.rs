use crate::core::BindingId;
use crate::types::{TypedExpr, TypedExprKind, TypedLeaf};

pub(super) struct LocalMentions<F> {
    is_sought: F,
}

impl<F: Fn(BindingId) -> bool> LocalMentions<F> {
    pub(super) fn of(is_sought: F) -> Self {
        Self { is_sought }
    }

    pub(super) fn appear_in(&self, expr: &TypedExpr) -> bool {
        match expr.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => (self.is_sought)(binding),
            _ => expr
                .children()
                .into_iter()
                .any(|child| self.appear_in(child)),
        }
    }
}
