use crate::core::BindingId;
use crate::ownership::ResultTie;
use crate::types::{SharingHolders, StoringConstructor, Type, TypeDeclarations, TypedLambda};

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

    pub(super) fn of_parameters(function: &TypedLambda, declared: &TypeDeclarations) -> Self {
        let parameters = function.params.iter().map(|parameter| &parameter.ty);
        let holders = SharingHolders::new(declared);
        let constructor = StoringConstructor::of(function);
        if constructor.is_some_and(|built| holders.may_hold_functions(built.owner(), parameters)) {
            Self::SharingSignature
        } else {
            Self::Signature
        }
    }

    pub(super) fn inner(self) -> Self {
        match self {
            Self::StaticResult => Self::StaticResult,
            Self::SharingSignature | Self::SharedField => Self::SharedField,
            Self::Signature | Self::Value => Self::Value,
        }
    }

    pub(super) fn inside(
        self,
        holder: BindingId,
        arguments: &[Type],
        declared: &TypeDeclarations,
    ) -> Self {
        let holders = SharingHolders::new(declared);
        match self.inner() {
            Self::Value if holders.may_hold_functions(holder, arguments.iter()) => {
                Self::SharedField
            }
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
