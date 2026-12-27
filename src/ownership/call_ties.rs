use crate::core::BindingId;
use crate::types::{PassedCall, TemplateTies, TypedExpr};

pub trait CallTies {
    fn of(&self, call: PassedCall<'_>) -> Option<TemplateTies>;

    fn closures_traced_through(&self, callee: &TypedExpr) -> Vec<BindingId>;
}

impl<T: CallTies + ?Sized> CallTies for &T {
    fn of(&self, call: PassedCall<'_>) -> Option<TemplateTies> {
        (**self).of(call)
    }

    fn closures_traced_through(&self, callee: &TypedExpr) -> Vec<BindingId> {
        (**self).closures_traced_through(callee)
    }
}
