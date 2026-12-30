use crate::core::BindingId;
use crate::ownership::call_ties::CallTies;
use crate::types::TypedProgram;

pub trait CallScope<'p> {
    fn program(&self) -> &'p TypedProgram;

    fn ties(&self) -> &dyn CallTies;

    fn is_mutable(&self, local: BindingId) -> bool;
}
