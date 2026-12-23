use super::type_context::TypeContext;
use crate::types::Type;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum SlicePlace {
    BorrowingReceiver,
    Expected,
    Inferred,
}

impl SlicePlace {
    pub(super) fn declared_as(ty: &Type) -> Self {
        if ty.is_concrete() {
            Self::Expected
        } else {
            Self::Inferred
        }
    }

    pub(super) fn of_a_branch(self) -> Self {
        match self {
            Self::Expected => Self::Expected,
            Self::BorrowingReceiver | Self::Inferred => Self::Inferred,
        }
    }

    pub(super) fn of_a_part(self, declared: Self) -> Self {
        match self {
            Self::Expected => Self::Expected,
            Self::BorrowingReceiver | Self::Inferred => declared,
        }
    }
}

impl From<TypeContext> for SlicePlace {
    fn from(context: TypeContext) -> Self {
        match context {
            TypeContext::Known => Self::Expected,
            TypeContext::Unknown => Self::Inferred,
        }
    }
}
