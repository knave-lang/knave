use super::type_context::TypeContext;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum SlicePlace {
    Expected,
    Read,
    Inferred,
}

impl SlicePlace {
    pub(super) fn of_a_branch(self) -> Self {
        match self {
            Self::Read => Self::Inferred,
            place => place,
        }
    }

    pub(super) fn of_a_part(self, declared: Self) -> Self {
        match self {
            Self::Expected => Self::Expected,
            Self::Read | Self::Inferred => declared,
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
