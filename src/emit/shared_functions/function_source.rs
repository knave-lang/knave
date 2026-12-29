use crate::core::BindingId;
use crate::ownership::LambdaAddress;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum FunctionSource {
    Named(BindingId),
    Closure(LambdaAddress),
}
