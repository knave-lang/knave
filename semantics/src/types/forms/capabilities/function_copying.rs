use crate::types::typed::TypedExpr;

pub(in crate::types) trait FunctionCopying {
    fn copy_bound_function(&self, value: TypedExpr) -> TypedExpr;
    fn binds_function(&self, value: &TypedExpr) -> bool;
}
