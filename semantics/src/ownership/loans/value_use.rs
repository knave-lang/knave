use super::held_value::HeldValue;
use super::locals::UseKind;
use crate::source::Span;

pub struct ValueUse {
    pub value: HeldValue,
    pub span: Span,
    pub kind: UseKind,
}

impl ValueUse {
    pub fn read(value: HeldValue, span: Span) -> Self {
        Self {
            value,
            span,
            kind: UseKind::Read,
        }
    }

    pub fn dropped(value: HeldValue, span: Span) -> Self {
        Self {
            value,
            span,
            kind: UseKind::Dropped,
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
