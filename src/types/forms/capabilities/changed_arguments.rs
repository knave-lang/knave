use crate::types::typed::TypedExpr;

pub(in crate::types) trait ChangedArguments {
    fn changes_argument_at(&self, callee: &TypedExpr, position: usize) -> bool;
}
