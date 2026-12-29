use crate::core::BindingId;
use crate::types::{TypedExpr, TypedLambda};

pub struct NamedClosure<'e> {
    pub name: BindingId,
    pub bound: &'e TypedExpr,
    pub lambda: &'e TypedLambda,
}
