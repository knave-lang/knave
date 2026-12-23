use crate::core::BindingId;
use crate::types::{PassedCall, TemplateTies, TypedExpr};

pub trait CallTies {
    fn of(&self, call: PassedCall<'_>) -> Option<TemplateTies>;

    fn closures_traced_through(&self, callee: &TypedExpr) -> Vec<BindingId>;
}
