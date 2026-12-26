use crate::types::{InheritedRules, LearnedFacts};

#[derive(Default)]
pub(super) struct RunMemory {
    pub(super) without_pins: LearnedFacts,
    pub(super) latest: LearnedFacts,
    pub(super) copies: InheritedRules,
}
