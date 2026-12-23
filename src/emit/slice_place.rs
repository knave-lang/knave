use super::type_context::TypeContext;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum SlicePlace {
    Expected,
    Read,
    Inferred,
    Lent,
    Unsliced,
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
            Self::Lent => declared.lent(),
            Self::Unsliced => Self::Unsliced,
        }
    }

    pub(super) fn of_a_borrowed_place(self) -> Self {
        match self {
            Self::Unsliced => Self::Unsliced,
            _ => Self::Lent,
        }
    }

    pub(super) fn lent(self) -> Self {
        match self {
            Self::Inferred => Self::Lent,
            place => place,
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
