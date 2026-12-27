use super::slot_type::SlotType;
use crate::core::BindingId;
use crate::types::TypeVar;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum TypeReach {
    Open,
    AfterSibling,
    Let(BindingId),
    Assigned,
    Written,
}

impl TypeReach {
    pub(super) fn of_a_result(self) -> Self {
        match self {
            Self::AfterSibling => Self::AfterSibling,
            _ => Self::Open,
        }
    }

    pub(super) fn into_a_rebinding(rebound: usize) -> Self {
        if rebound == 1 {
            Self::Written
        } else {
            Self::Assigned
        }
    }

    pub(super) fn of_a_rebinding(rebound: usize) -> Self {
        if rebound == 1 {
            Self::Written
        } else {
            Self::Open
        }
    }
}

#[derive(Clone, Copy)]
pub(super) enum SlotSource {
    Known(SlotType),
    Slot(TypeVar),
}

#[derive(Clone, Copy)]
pub(super) struct SlotEntry {
    pub(super) source: SlotSource,
    pub(super) reach: TypeReach,
}
