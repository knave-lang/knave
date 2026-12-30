use crate::source::Span;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Site {
    span: Span,
    ordinal: usize,
}

impl From<Span> for Site {
    fn from(span: Span) -> Self {
        Self { span, ordinal: 0 }
    }
}

impl Site {
    pub fn span(self) -> Span {
        self.span
    }

    pub fn numbered(span: Span, ordinal: usize) -> Self {
        Self { span, ordinal }
    }
}
