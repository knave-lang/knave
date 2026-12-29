use super::held_value::HeldValue;
use crate::source::Span;

pub struct ValueUse {
    pub value: HeldValue,
    pub span: Span,
}
