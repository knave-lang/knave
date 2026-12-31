use crate::source::Span;

pub enum DroppedValue {
    Local(Span),
    BlockLocal(Span),
    Temporary(Span),
    InlinedTemplate(Span),
    FunctionParameter(Span),
    ClosureParameter(Span),
    HeldReference(Span),
}

impl DroppedValue {
    pub fn span(&self) -> Span {
        match self {
            Self::Local(span)
            | Self::BlockLocal(span)
            | Self::Temporary(span)
            | Self::InlinedTemplate(span)
            | Self::FunctionParameter(span)
            | Self::ClosureParameter(span)
            | Self::HeldReference(span) => *span,
        }
    }

    pub fn is_block_local(&self) -> bool {
        matches!(self, Self::BlockLocal(_))
    }
}
