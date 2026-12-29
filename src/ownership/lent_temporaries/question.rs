use super::read::Read;
use super::stored_views::StoredViews;
use super::text_references::TextReferences;
use crate::ownership::loan_slots::WantedSlots;
use crate::types::TypedExpr;

#[derive(PartialEq, Eq, Hash)]
pub(super) struct Question {
    asked: Asked,
    value: *const TypedExpr,
    wanted: WantedSlots,
    views: StoredViews,
    text: TextReferences,
}

#[derive(PartialEq, Eq, Hash)]
enum Asked {
    WhatItLends,
    WhatItHolds,
}

impl Question {
    pub(super) fn asked_by(
        read: &Read,
        (views, text): (StoredViews, TextReferences),
    ) -> Option<Self> {
        let (asked, (value, wanted)) = match read {
            Read::Lent(part) => (Asked::WhatItLends, part),
            Read::Held(part) => (Asked::WhatItHolds, part),
            _ => return None,
        };
        Some(Self {
            asked,
            value: std::ptr::from_ref(*value),
            wanted: wanted.clone(),
            views,
            text,
        })
    }
}
