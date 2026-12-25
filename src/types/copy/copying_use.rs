use crate::source::Span;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CopyingUse {
    Again(Span),
    BesideChange(Span),
    ChangeInLoop(Span),
}

impl CopyingUse {
    pub fn span(self) -> Span {
        match self {
            Self::Again(span) | Self::BesideChange(span) | Self::ChangeInLoop(span) => span,
        }
    }
}
