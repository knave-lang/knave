#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TypePosition {
    Signature,
    StaticResult,
    Value,
}

impl TypePosition {
    pub fn inner(self) -> Self {
        match self {
            Self::StaticResult => Self::StaticResult,
            Self::Signature | Self::Value => Self::Value,
        }
    }

    pub fn hides_functions(self) -> bool {
        match self {
            Self::Signature | Self::StaticResult => true,
            Self::Value => false,
        }
    }
}
