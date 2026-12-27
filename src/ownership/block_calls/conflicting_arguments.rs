use rustc_hash::FxHashSet;

use super::receiver_loan::ReceiverLoan;
use crate::core::BindingId;
use crate::ownership::ChangedLocals;
use crate::types::{
    ChangedRoot, PassedCall, Type, TypedArgument, TypedExpr, TypedExprKind, TypedLeaf,
    WrittenBorrows,
};

pub struct ConflictingArguments<'a> {
    callee: &'a TypedExpr,
    parameters: &'a [Type],
    arguments: &'a [TypedArgument],
    receiver: ReceiverLoan,
}

impl<'a> ConflictingArguments<'a> {
    pub fn of(call: PassedCall<'a>) -> Self {
        Self::of_trait_method(call, ReceiverLoan::AsAnyArgument)
    }

    pub fn of_trait_method(
        PassedCall { callee, arguments }: PassedCall<'a>,
        receiver: ReceiverLoan,
    ) -> Self {
        Self {
            callee,
            parameters: callee.ty.parameters().unwrap_or_default(),
            arguments,
            receiver,
        }
    }

    pub(super) fn last(&self, mutable_locals: &FxHashSet<BindingId>) -> Option<usize> {
        self.last_mentioning_a_mutable_callee(mutable_locals)
            .max(self.last_beside_a_loan())
    }

    fn last_beside_a_loan(&self) -> Option<usize> {
        if !self.lend_mutably() {
            return None;
        }
        self.last_mentioning_a_lent_place()
            .max(self.last_behind_a_loan())
    }

    pub fn last_behind_a_loan(&self) -> Option<usize> {
        if !self.lend_mutably() {
            return None;
        }
        self.last_reading_a_place_lent_before()
            .max(self.last_changing_a_passed_on_place())
    }

    pub fn movable(&self) -> impl Iterator<Item = usize> + '_ {
        (0..self.arguments.len()).filter(|position| !self.stays_in_the_call(*position))
    }

    pub fn takes_mutably(&self, position: usize) -> bool {
        ChangedRoot::takes_mutably(&self.arguments[position], self.parameters.get(position))
    }

    fn lend_mutably(&self) -> bool {
        (0..self.arguments.len()).any(|position| self.takes_mutably(position))
    }

    fn stays_in_the_call(&self, position: usize) -> bool {
        self.changed_root(position).is_some() || self.is_place_lent_after_the_arguments(position)
    }

    fn is_place_lent_after_the_arguments(&self, position: usize) -> bool {
        self.loan_of(position) == ReceiverLoan::AfterTheArguments
            && WrittenBorrows::beneath_every_layer(&self.arguments[position].value)
                .place_root()
                .is_some()
    }

    fn changed_root(&self, position: usize) -> Option<BindingId> {
        let parameter = self.parameters.get(position);
        ChangedRoot::place_changed_by(&self.arguments[position], parameter)?.place_root()
    }

    fn loan_of(&self, position: usize) -> ReceiverLoan {
        if position == 0 {
            self.receiver
        } else {
            ReceiverLoan::AsAnyArgument
        }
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

    fn last_reading_a_place_lent_before(&self) -> Option<usize> {
        let lent = self.places_lent(Self::root_lent_before_later_arguments);
        (0..self.arguments.len()).rposition(|position| {
            self.changed_root(position).is_none()
                && lent.iter().any(|&(lent_at, binding)| {
                    lent_at < position && self.arguments[position].value.mentions_local(binding)
                })
        })
    }

    fn last_changing_a_passed_on_place(&self) -> Option<usize> {
        let passed_on = self.places_lent(Self::root_passed_on_mutably);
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

    fn places_lent(
        &self,
        root_lent_at: impl Fn(&Self, usize) -> Option<BindingId>,
    ) -> Vec<(usize, BindingId)> {
        (0..self.arguments.len())
            .filter_map(|position| Some((position, root_lent_at(self, position)?)))
            .collect()
    }

    fn root_lent_before_later_arguments(&self, position: usize) -> Option<BindingId> {
        match self.loan_of(position) {
            ReceiverLoan::AsAnyArgument => ChangedRoot::of_new_loan(&self.arguments[position]),
            ReceiverLoan::AfterTheArguments => None,
            ReceiverLoan::BeforeTheArguments => self.changed_root(position),
        }
    }

    fn root_passed_on_mutably(&self, position: usize) -> Option<BindingId> {
        match self.loan_of(position) {
            ReceiverLoan::AfterTheArguments => self.changed_root(position),
            ReceiverLoan::AsAnyArgument | ReceiverLoan::BeforeTheArguments => {
                let parameter = self.parameters.get(position);
                ChangedRoot::of_mutable_reborrow(&self.arguments[position], parameter)
            }
        }
    }
}
