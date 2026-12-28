use crate::types::TypedExpr;

#[derive(Clone, Copy)]
pub struct CoercedValue<'e> {
    pub value: &'e TypedExpr,
    pub layers: usize,
}
