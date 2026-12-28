use crate::types::{TypedArgument, TypedExpr};

#[derive(Clone, Copy)]
pub struct KeptCall<'e> {
    pub argument: &'e TypedArgument,
    pub outliving: &'e TypedExpr,
}
