use crate::core::BindingId;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum SlotType {
    Unknown,
    Named(BindingId),
    TakesFunction(BindingId),
    Unnamed(usize),
    Pointer,
    Captured,
    Constructed(BindingId),
}

impl SlotType {
    pub(super) fn joined(self, other: Self) -> Self {
        match (self, other) {
            _ if self == other => self,
            (Self::Unknown, _) => other,
            (_, Self::Unknown) => self,
            (Self::Captured | Self::Constructed(_), _)
            | (_, Self::Captured | Self::Constructed(_)) => Self::Captured,
            (Self::TakesFunction(_), _) => self,
            (_, Self::TakesFunction(_)) => other,
            _ => Self::Pointer,
        }
    }
}
