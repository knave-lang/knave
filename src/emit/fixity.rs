#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Fixity {
    Evident,
    FallbackLiteral,
    Derived,
    OpenCall,
    Literal,
    Unfixed,
}

impl Fixity {
    pub(super) fn once_read(self) -> Self {
        match self {
            Self::Derived | Self::OpenCall => Self::Evident,
            fixity => fixity,
        }
    }
}
