use rustc_hash::FxHashSet;

use super::conflicting_arguments::ConflictingArguments;
use super::held_loans::HeldLoans;
use crate::core::BindingId;
use crate::types::{PassedCall, TypedExprKind, TypedLeaf};

pub(super) struct PlainCallArguments<'a> {
    call: PassedCall<'a>,
    conflicts: ConflictingArguments<'a>,
    mutable_locals: &'a FxHashSet<BindingId>,
}

impl<'a> PlainCallArguments<'a> {
    pub(super) fn of(call: PassedCall<'a>, mutable_locals: &'a FxHashSet<BindingId>) -> Self {
        Self {
            call,
            conflicts: ConflictingArguments::of(call),
            mutable_locals,
        }
    }

    pub(super) fn bound_early(&self, held: &HeldLoans) -> Vec<usize> {
        let in_order = self.in_order();
        if self.conflicts.break_a_held_loan(&in_order, held) {
            self.without_mutable_loans()
        } else {
            in_order
        }
    }

    fn in_order(&self) -> Vec<usize> {
        let last = self
            .last_beside_a_loan()
            .max(self.conflicts.last_behind_a_loan());
        Self::up_to(last, self.conflicts.movable())
    }

    fn without_mutable_loans(&self) -> Vec<usize> {
        let taken = (0..self.call.arguments.len())
            .filter(|position| !self.conflicts.takes_mutably(*position));
        Self::up_to(self.last_beside_a_loan(), taken)
    }

    fn up_to(last: Option<usize>, positions: impl Iterator<Item = usize>) -> Vec<usize> {
        let Some(last) = last else {
            return Vec::new();
        };
        positions.take_while(|position| *position <= last).collect()
    }

    fn last_beside_a_loan(&self) -> Option<usize> {
        self.last_mentioning_a_mutable_callee()
            .max(self.conflicts.last_beside_a_loan())
    }

    fn last_mentioning_a_mutable_callee(&self) -> Option<usize> {
        let TypedExprKind::Leaf(TypedLeaf::Local(callee)) = self.call.callee.kind else {
            return None;
        };
        if !self.mutable_locals.contains(&callee) {
            return None;
        }
        (self.call.arguments.iter()).rposition(|argument| argument.value.mentions_local(callee))
    }
}
