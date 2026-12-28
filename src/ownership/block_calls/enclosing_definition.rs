use crate::types::{TypedExpr, TypedProgram};

#[derive(Clone, Copy)]
pub(super) struct EnclosingDefinition<'p> {
    pub program: &'p TypedProgram,
    pub value: Option<&'p TypedExpr>,
}
