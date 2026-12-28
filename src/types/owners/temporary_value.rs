use crate::types::{TypedExpr, TypedExprKind};

pub struct TemporaryValue;

impl TemporaryValue {
    pub fn is_built_by(value: &TypedExpr) -> bool {
        match &value.kind {
            TypedExprKind::Leaf(_) | TypedExprKind::Deref(_) => false,
            TypedExprKind::Borrow(..) => true,
            _ => !value.is_place(),
        }
    }
}
