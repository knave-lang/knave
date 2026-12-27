use super::typed::{TypedExpr, TypedExprKind, TypedLeaf};
use crate::core::BindingId;

pub struct SoughtLocals<F> {
    is_sought: F,
}

impl<F: Fn(BindingId) -> bool> SoughtLocals<F> {
    pub fn new(is_sought: F) -> Self {
        Self { is_sought }
    }

    pub fn appear_in(&self, expr: &TypedExpr) -> bool {
        match expr.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(local)) => (self.is_sought)(local),
            _ => (expr.children().into_iter()).any(|child| self.appear_in(child)),
        }
    }
}
