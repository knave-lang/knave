use crate::ownership::ResultTie;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TypePosition {
    Signature,
    StaticResult,
    Value,
}

impl TypePosition {
    pub(super) fn of_result(tie: ResultTie) -> Self {
        match tie {
            ResultTie::NamedLifetime | ResultTie::LentParameter => Self::Signature,
            ResultTie::Untied => Self::StaticResult,
        }
    }

    pub(super) fn inner(self) -> Self {
        match self {
            Self::StaticResult => Self::StaticResult,
            Self::Signature | Self::Value => Self::Value,
        }
    }
}
