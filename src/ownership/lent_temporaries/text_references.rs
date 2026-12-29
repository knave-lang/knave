use crate::types::Type;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum TextReferences {
    Lent,
    ReadOutOfAHolder,
}

impl TextReferences {
    pub(super) fn copy(self, borrowed: &Type) -> bool {
        matches!(self, Self::ReadOutOfAHolder) && borrowed.is_held_as_view()
    }
}
