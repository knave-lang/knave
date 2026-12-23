use crate::types::TypedExpr;

#[derive(Clone, Copy)]
pub struct KeptCall<'e> {
    pub argument: &'e TypedExpr,
    pub outliving: &'e TypedExpr,
}
