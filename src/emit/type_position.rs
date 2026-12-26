#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TypePosition {
    Signature,
    StaticResult,
    Value,
}

impl TypePosition {
    pub(super) fn inner(self) -> Self {
        match self {
            Self::StaticResult => Self::StaticResult,
            Self::Signature | Self::Value => Self::Value,
        }
    }
}
