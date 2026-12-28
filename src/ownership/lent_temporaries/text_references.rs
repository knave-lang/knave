use crate::types::Type;

#[derive(Clone, Copy)]
pub(super) enum TextReferences {
    Kept,
    CoercedOutOfAHolder,
    CoercedAway,
}

impl TextReferences {
    pub(super) fn read_from_a_holder(self) -> Self {
        match self {
            Self::Kept => Self::Kept,
            Self::CoercedOutOfAHolder | Self::CoercedAway => Self::CoercedAway,
        }
    }

    pub(super) fn copy(self, borrowed: &Type) -> bool {
        matches!(self, Self::CoercedAway) && borrowed.is_held_as_view()
    }
}
