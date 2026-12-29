use crate::types::TypedExpr;

pub trait RunningCallees {
    fn include(&self, callee: &TypedExpr) -> bool;
}
