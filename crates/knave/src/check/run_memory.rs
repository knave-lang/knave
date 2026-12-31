use crate::types::{InheritedRules, LearnedFacts};

pub(super) struct RunMemory {
    pub(super) without_pins: LearnedFacts,
    pub(super) latest: LearnedFacts,
    pub(super) copies: InheritedRules,
}

impl RunMemory {
    pub(super) fn starting_from(latest: LearnedFacts) -> Self {
        Self {
            latest,
            without_pins: LearnedFacts::default(),
            copies: InheritedRules::default(),
        }
    }
}
