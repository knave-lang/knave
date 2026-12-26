use crate::core::BindingId;
use crate::types::{TypedExpr, TypedExprKind, TypedLeaf};

pub struct NamedCallee;

impl NamedCallee {
    pub fn of(callee: &TypedExpr) -> Option<BindingId> {
        match callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(function, _) | TypedLeaf::Local(function)) => {
                Some(function)
            }
            _ => None,
        }
    }
}
