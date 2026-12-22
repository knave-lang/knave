use crate::core::BindingId;
use crate::ownership::Subtree;
use crate::types::TypedExpr;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum SlotType {
    Unknown,
    Named(BindingId),
    TakesFunction(BindingId),
    Unnamed(usize),
    Pointer,
    Captured,
}

impl SlotType {
    pub(super) fn of_closure(closure: &TypedExpr, unnamed: usize) -> Self {
        if Subtree::first_capture(closure).is_some() {
            Self::Captured
        } else {
            Self::Unnamed(unnamed)
        }
    }

    pub(super) fn joined(self, other: Self) -> Self {
        match (self, other) {
            (Self::Captured, _) | (_, Self::Captured) => Self::Captured,
            (Self::Unknown, _) => other,
            (Self::TakesFunction(_), _) | (_, Self::Unknown) => self,
            (_, Self::TakesFunction(_)) => other,
            _ if self == other => self,
            _ => Self::Pointer,
        }
    }
}
