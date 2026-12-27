use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::ownership::ChangedLocals;
use crate::types::{
    ChangedRoot, PassedCall, Type, TypedArgument, TypedExpr, TypedExprKind, TypedLeaf,
};

pub struct ConflictingArguments<'a> {
    callee: &'a TypedExpr,
    parameters: &'a [Type],
    arguments: &'a [TypedArgument],
}

impl<'a> ConflictingArguments<'a> {
    pub fn of(PassedCall { callee, arguments }: PassedCall<'a>) -> Self {
        Self {
            callee,
            parameters: callee.ty.parameters().unwrap_or_default(),
            arguments,
        }
    }

    pub(super) fn last(&self, mutable_locals: &FxHashSet<BindingId>) -> Option<usize> {
        let last_mentioning_the_callee = self.last_mentioning_a_mutable_callee(mutable_locals);
        if !self.take_a_place_mutably() {
            return last_mentioning_the_callee;
        }
        last_mentioning_the_callee
            .max(self.last_mentioning_a_lent_place())
            .max(self.last_changing_a_passed_on_place())
    }

    fn take_a_place_mutably(&self) -> bool {
        (0..self.arguments.len()).any(|position| self.takes_mutably(position))
    }

    pub fn takes_mutably(&self, position: usize) -> bool {
        ChangedRoot::takes_mutably(&self.arguments[position], self.parameters.get(position))
    }

    fn last_mentioning_a_mutable_callee(
        &self,
        mutable_locals: &FxHashSet<BindingId>,
    ) -> Option<usize> {
        let TypedExprKind::Leaf(TypedLeaf::Local(callee)) = self.callee.kind else {
            return None;
        };
        if !mutable_locals.contains(&callee) {
            return None;
        }
        (self.arguments.iter()).rposition(|argument| argument.value.mentions_local(callee))
    }

    fn last_mentioning_a_lent_place(&self) -> Option<usize> {
        let lent: Vec<BindingId> = self
            .arguments
            .iter()
            .filter_map(ChangedRoot::of_new_loan)
            .collect();
        (0..self.arguments.len()).rposition(|position| {
            !self.takes_mutably(position)
                && lent
                    .iter()
                    .any(|binding| self.arguments[position].value.mentions_local(*binding))
        })
    }

    fn last_changing_a_passed_on_place(&self) -> Option<usize> {
        let passed_on = self.places_passed_on_mutably();
        let &(first_passed_at, _) = passed_on.first()?;
        let later = first_passed_at + 1;
        let last_after =
            self.arguments[later..]
                .iter()
                .enumerate()
                .rposition(|(offset, argument)| {
                    let changed = ChangedLocals::in_value(&argument.value);
                    passed_on.iter().any(|&(passed_at, binding)| {
                        passed_at < later + offset && changed.contains(binding)
                    })
                })?;
        Some(later + last_after)
    }

    fn places_passed_on_mutably(&self) -> Vec<(usize, BindingId)> {
        self.arguments
            .iter()
            .enumerate()
            .filter_map(|(position, argument)| {
                let parameter = self.parameters.get(position);
                Some((
                    position,
                    ChangedRoot::of_mutable_reborrow(argument, parameter)?,
                ))
            })
            .collect()
    }
}
