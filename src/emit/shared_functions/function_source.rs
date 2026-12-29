use crate::core::BindingId;
use crate::types::TypedLambda;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum FunctionSource {
    Named(BindingId),
    Closure(*const TypedLambda),
}
