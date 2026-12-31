use super::held_value::HeldValue;
use super::locals::UseKind;
use crate::core::BindingId;
use crate::source::Span;

#[derive(Clone, Copy)]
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

    pub fn received(value: HeldValue, span: Span) -> Self {
        Self {
            value,
            span,
            kind: UseKind::Received,
        }
    }

    pub fn names(&self, binding: BindingId) -> bool {
        self.value.binding() == binding && self.kind == UseKind::Read
    }
}
