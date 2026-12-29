use super::held_value::HeldValue;
use crate::source::Span;

pub struct ValueUse {
    pub value: HeldValue,
    pub span: Span,
    pub kind: UseKind,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum UseKind {
    Read,
    Received,
}

impl ValueUse {
    pub fn read(value: HeldValue, span: Span) -> Self {
        Self {
            value,
            span,
            kind: UseKind::Read,
        }
    }

    pub fn received(value: HeldValue, span: Span) -> Self {
        Self {
            value,
            span,
            kind: UseKind::Received,
        }
    }
}
