use rustc_hash::FxHashSet;

use super::conflicting_arguments::ConflictingArguments;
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

    pub(super) fn bound_early(&self) -> Vec<usize> {
        let Some(last) = self.last_beside_a_loan() else {
            return Vec::new();
        };
        (0..=last)
            .filter(|position| !self.conflicts.takes_mutably(*position))
            .collect()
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
