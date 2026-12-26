use super::typed::{TypedArgument, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf};
use crate::core::BindingId;

pub struct CalledFunction<'p, 'e> {
    pub function: BindingId,
    pub lambda: &'p TypedLambda,
    pub arguments: &'e [TypedArgument],
}

impl CalledFunction<'_, '_> {
    pub fn global(callee: &TypedExpr) -> Option<BindingId> {
        match callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(function, _)) => Some(function),
            _ => None,
        }
    }
}
