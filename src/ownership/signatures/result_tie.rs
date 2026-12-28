use crate::types::TypePosition;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ResultTie {
    NamedLifetime,
    LentParameter,
    Untied,
}

impl ResultTie {
    pub fn position(self) -> TypePosition {
        match self {
            Self::NamedLifetime | Self::LentParameter => TypePosition::Signature,
            Self::Untied => TypePosition::StaticResult,
        }
    }

    pub fn is_named(self) -> bool {
        self == Self::NamedLifetime
    }

    pub fn is_untied(self) -> bool {
        self == Self::Untied
    }
}
