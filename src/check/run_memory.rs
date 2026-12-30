use super::checked_program::CheckedProgram;
use super::refused_typing::RefusedTyping;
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

    pub(super) fn learn_from(&mut self, first: &CheckedProgram) {
        self.without_pins = first.learned.clone();
        self.copies = InheritedRules::of_copies_in(&first.program);
    }

    pub(super) fn learn_from_refused(&mut self, refused: &RefusedTyping) {
        self.latest = self.latest.knowing(refused.run.unreached.clone());
    }
}
