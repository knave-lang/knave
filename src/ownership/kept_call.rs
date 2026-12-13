use crate::core::BindingId;
use crate::types::TypedExpr;

#[derive(Clone, Copy)]
pub struct KeptCall<'e> {
    pub callee: BindingId,
    pub argument: &'e TypedExpr,
    pub outliving: &'e TypedExpr,
}
