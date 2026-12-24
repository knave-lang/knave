use crate::expand::RuleEntry;
use crate::interpret::Value;
use crate::source::Span;

pub struct RuleCall {
    pub entry: RuleEntry,
    pub arguments: Vec<Value>,
    pub span: Span,
    pub step_limit: u64,
}
