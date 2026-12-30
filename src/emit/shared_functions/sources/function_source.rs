use super::expression_address::ExpressionAddress;
use crate::core::BindingId;
use crate::ownership::LambdaAddress;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::emit::shared_functions) enum FunctionSource {
    Named(BindingId),
    Closure(LambdaAddress),
    TemplateClosure(ExpressionAddress),
    ParameterType,
}
