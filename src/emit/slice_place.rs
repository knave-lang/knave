use super::type_context::TypeContext;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum SlicePlace {
    BorrowingReceiver,
    Read,
    Expected,
    Inferred,
}

impl SlicePlace {
    pub(super) fn of_a_branch(self) -> Self {
        match self {
            Self::Expected => Self::Expected,
            Self::BorrowingReceiver | Self::Read | Self::Inferred => Self::Inferred,
        }
    }

    pub(super) fn of_a_part(self, declared: Self) -> Self {
        match self {
            Self::Expected => Self::Expected,
            Self::BorrowingReceiver | Self::Read | Self::Inferred => declared,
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
