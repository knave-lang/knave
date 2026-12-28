use super::read::Read;
use crate::ownership::loan_slots::WantedSlots;
use crate::types::TypedExpr;

#[derive(PartialEq, Eq, Hash)]
pub(super) enum Question {
    WhatItLends(*const TypedExpr, WantedSlots),
    WhatItHolds(*const TypedExpr, WantedSlots),
}

impl Question {
    pub(super) fn asked_by(read: &Read) -> Option<Self> {
        match read {
            Read::Lent((value, wanted)) => Some(Self::WhatItLends(
                std::ptr::from_ref(*value),
                wanted.clone(),
            )),
            Read::Held((value, wanted)) => Some(Self::WhatItHolds(
                std::ptr::from_ref(*value),
                wanted.clone(),
            )),
            _ => None,
        }
    }
}
