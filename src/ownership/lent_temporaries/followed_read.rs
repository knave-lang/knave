use super::read::{BoundRead, Part, Read};
use crate::core::BindingId;
use crate::ownership::loan_slots::WantedSlots;
use crate::types::TypedExpr;

#[derive(PartialEq, Eq, Hash)]
pub(super) struct FollowedRead {
    local: Option<BindingId>,
    asked: Asked,
    value: *const TypedExpr,
    wanted: WantedSlots,
}

#[derive(PartialEq, Eq, Hash)]
enum Asked {
    WhatItLends,
    WhatItHolds,
}

impl FollowedRead {
    pub(super) fn of(read: &Read) -> Option<Self> {
        match read {
            Read::Lent(part) => Some(Self::of_the_part(Asked::WhatItLends, part)),
            Read::Held(part) => Some(Self::of_the_part(Asked::WhatItHolds, part)),
            Read::Bound(BoundRead { local, next, .. }) => Some(Self {
                local: local.place_root(),
                ..Self::of(next)?
            }),
            _ => None,
        }
    }

    fn of_the_part(asked: Asked, (value, wanted): &Part) -> Self {
        Self {
            local: None,
            asked,
            value: std::ptr::from_ref(*value),
            wanted: wanted.clone(),
        }
    }
}
