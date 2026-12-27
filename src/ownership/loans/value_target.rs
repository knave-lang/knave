use crate::core::BindingId;
use crate::types::TypedExpr;

#[derive(Clone, Copy)]
pub enum ValueTarget<'l> {
    Operand(&'l TypedExpr, usize),
    Binder(BindingId),
    Callee,
    Value,
    Statement,
}
