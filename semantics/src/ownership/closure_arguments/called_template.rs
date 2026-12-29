use crate::core::RustTemplate;
use crate::types::{TypedExpr, TypedExprKind, TypedLeaf};

pub struct CalledTemplate;

impl CalledTemplate {
    pub fn of(callee: &TypedExpr) -> Option<&RustTemplate> {
        match &callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Rust(template)) => Some(template),
            _ => None,
        }
    }
}
