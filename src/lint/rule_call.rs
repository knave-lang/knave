use crate::core::BindingId;
use crate::interpret::Value;
use crate::source::Span;

pub struct RuleCall {
    pub entry: BindingId,
    pub arguments: Vec<Value>,
    pub span: Span,
    pub step_limit: u64,
}
