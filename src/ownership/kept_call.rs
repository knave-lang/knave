use crate::types::{TypedArgument, TypedExpr};

#[derive(Clone, Copy)]
pub struct KeptCall<'e> {
    pub call: &'e TypedExpr,
    pub argument: &'e TypedArgument,
    pub outliving: &'e TypedExpr,
}
