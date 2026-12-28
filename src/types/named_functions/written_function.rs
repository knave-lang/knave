use crate::types::{Type, TypedExpr, TypedExprKind, TypedLeaf};

pub struct WrittenFunction;

impl WrittenFunction {
    pub fn is_named_or_written_by(value: &TypedExpr) -> bool {
        match &value.kind {
            TypedExprKind::Fn(_) => true,
            TypedExprKind::Leaf(TypedLeaf::Global(..) | TypedLeaf::Rust(_)) => {
                matches!(value.ty, Type::Function(..))
            }
            _ => false,
        }
    }
}
