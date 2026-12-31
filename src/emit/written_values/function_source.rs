use crate::core::BindingId;
use crate::ownership::LambdaAddress;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::emit) enum FunctionSource {
    Named(BindingId),
    Closure(LambdaAddress),
}
