use crate::source::Span;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CopyingUse {
    Again(Span),
    BesideWrite(Span),
    WrittenInLoop(Span),
}

impl CopyingUse {
    pub fn span(self) -> Span {
        match self {
            Self::Again(span) | Self::BesideWrite(span) | Self::WrittenInLoop(span) => span,
        }
    }

    pub fn keeps_a_write(self) -> bool {
        matches!(self, Self::BesideWrite(_) | Self::WrittenInLoop(_))
    }
}
