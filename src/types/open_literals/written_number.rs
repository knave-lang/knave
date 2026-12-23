use super::literal_kind::LiteralKind;
use crate::source::Span;

#[derive(Clone, Copy)]
pub(in crate::types) struct WrittenNumber {
    pub kind: LiteralKind,
    pub span: Span,
}

impl WrittenNumber {
    pub(in crate::types) fn float_span(self) -> Option<Span> {
        (self.kind == LiteralKind::Float).then_some(self.span)
    }
}
