use crate::ownership::ResultTie;
use crate::types::StructDefinition;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TypePosition {
    Signature,
    SharingSignature,
    StaticResult,
    Value,
    SharedField,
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
            Self::SharingSignature | Self::SharedField => Self::SharedField,
            Self::Signature | Self::Value => Self::Value,
        }
    }

    pub(super) fn inside(self, structure: &StructDefinition) -> Self {
        match self.inner() {
            Self::Value if structure.shares_a_parameter() => Self::SharedField,
            position => position,
        }
    }

    pub(super) fn is_signature(self) -> bool {
        matches!(self, Self::Signature | Self::SharingSignature)
    }

    pub(super) fn allows_impl(self) -> bool {
        self.is_signature() || self == Self::StaticResult
    }
}
