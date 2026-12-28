use super::arm_exit::ArmExit;
use super::discarded_arms::DiscardedArms;
use crate::types::{TypedArm, TypedBinder, TypedBlock};

#[derive(Default)]
pub struct LeftArms<'w> {
    exits: Vec<ArmExit<'w>>,
    discarded: DiscardedArms,
    kept: Vec<&'w TypedBinder>,
}

impl<'w> LeftArms<'w> {
    pub fn discard_leading_values(&mut self, block: &TypedBlock) {
        self.discarded.discard_leading_values(block);
    }

    pub fn have_discarded(&self, arm: &TypedArm) -> bool {
        self.discarded.include(arm)
    }

    pub fn keep(&mut self, names: Vec<&'w TypedBinder>) {
        self.kept.extend(names);
    }

    pub fn kept_count(&self) -> usize {
        self.kept.len()
    }

    pub fn end_kept_since(&mut self, count: usize) -> Vec<&'w TypedBinder> {
        self.kept.split_off(count)
    }

    pub fn leave(&mut self, exit: ArmExit<'w>) {
        if !exit.holds_nothing() && !self.have_discarded(exit.arm()) {
            self.exits.push(exit);
        }
    }

    pub fn into_exits(self) -> Vec<ArmExit<'w>> {
        self.exits
    }
}
