use std::cell::RefCell;

use rustc_hash::FxHashSet;

use crate::ownership::loan_slots::WantedSlots;
use crate::types::TypedExpr;

#[derive(Default)]
pub(super) struct SettledQuestions {
    unanswered: RefCell<FxHashSet<Question>>,
}

#[derive(PartialEq, Eq, Hash)]
pub(super) struct Question {
    asked: Asked,
    value: *const TypedExpr,
    wanted: WantedSlots,
}

#[derive(PartialEq, Eq, Hash)]
enum Asked {
    WhatItLends,
    WhatItHolds,
}

impl SettledQuestions {
    pub(super) fn include(&self, question: &Question) -> bool {
        self.unanswered.borrow().contains(question)
    }

    pub(super) fn settle(&self, question: Question) {
        self.unanswered.borrow_mut().insert(question);
    }
}

impl Question {
    pub(super) fn what_lends(value: &TypedExpr, wanted: &WantedSlots) -> Self {
        Self::about(Asked::WhatItLends, value, wanted)
    }

    pub(super) fn what_holds(value: &TypedExpr, wanted: &WantedSlots) -> Self {
        Self::about(Asked::WhatItHolds, value, wanted)
    }

    fn about(asked: Asked, value: &TypedExpr, wanted: &WantedSlots) -> Self {
        Self {
            asked,
            value: std::ptr::from_ref(value),
            wanted: wanted.clone(),
        }
    }
}
