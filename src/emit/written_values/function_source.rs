use super::expression_address::ExpressionAddress;
use crate::core::BindingId;
use crate::ownership::LambdaAddress;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::emit) enum FunctionSource {
    Named(BindingId),
    Closure(LambdaAddress),
    TemplateClosure(ExpressionAddress),
}

impl FunctionSource {
    pub(in crate::emit) fn is_closure(self) -> bool {
        matches!(self, Self::Closure(_) | Self::TemplateClosure(_))
    }
}
