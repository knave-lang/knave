use crate::core::BindingId;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum SlotType {
    Unknown,
    Named(BindingId),
    TakesFunction(BindingId),
    Unnamed(usize),
    LendingClosure(usize),
    Pointer,
    Captured,
    Returned(BindingId),
}

impl SlotType {
    pub(super) fn joined(self, other: Self) -> Self {
        match (self, other) {
            _ if self == other => self,
            (Self::Unknown, _) => other,
            (_, Self::Unknown) => self,
            (Self::Captured | Self::Returned(_), _) | (_, Self::Captured | Self::Returned(_)) => {
                Self::Captured
            }
            (Self::TakesFunction(_), _) => self,
            (_, Self::TakesFunction(_)) => other,
            _ => Self::Pointer,
        }
    }
}
