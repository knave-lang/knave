use super::placement::CertainUses;
use crate::core::BindingId;
use crate::ownership::ChangedLocals;
use crate::ownership::loans::LoanPlace;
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

    pub(super) fn last(
        &self,
        is_mutable: impl Fn(BindingId) -> bool,
        uses: CertainUses<'_>,
    ) -> Option<usize> {
        self.last_mentioning_a_mutable_callee(is_mutable)
            .max(self.last_mentioning_a_lent_place())
            .max(self.last_computed_from_a_lent_place(uses))
            .max(self.last_changing_a_passed_on_place())
    }

    pub fn binds_first(&self, position: usize, last: usize) -> bool {
        position <= last && !self.stays_in_the_call(position)
    }

    fn stays_in_the_call(&self, position: usize) -> bool {
        let parameter = self.parameters.get(position);
        ChangedRoot::place_changed_by(&self.arguments[position], parameter)
            .is_some_and(|place| place.place_root().is_some())
    }

    pub fn takes_mutably(&self, position: usize) -> bool {
        ChangedRoot::takes_mutably(&self.arguments[position], self.parameters.get(position))
    }

    fn last_mentioning_a_mutable_callee(
        &self,
        is_mutable: impl Fn(BindingId) -> bool,
    ) -> Option<usize> {
        let TypedExprKind::Leaf(TypedLeaf::Local(callee)) = self.callee.kind else {
            return None;
        };
        if !is_mutable(callee) {
            return None;
        }
        (self.arguments.iter()).rposition(|argument| argument.value.mentions_local(callee))
    }

    fn last_mentioning_a_lent_place(&self) -> Option<usize> {
        let lent: Vec<BindingId> = self
            .arguments
            .iter()
            .filter_map(ChangedRoot::place_of_new_loan)
            .filter_map(TypedExpr::place_root)
            .collect();
        (0..self.arguments.len()).rposition(|position| {
            !self.takes_mutably(position)
                && lent
                    .iter()
                    .any(|binding| self.arguments[position].value.mentions_local(*binding))
        })
    }

    fn last_computed_from_a_lent_place(&self, uses: CertainUses<'_>) -> Option<usize> {
        (0..self.arguments.len()).rposition(|position| {
            self.is_a_computed_loan(position)
                && (self.places_lent_before(position))
                    .any(|lent| uses.overlap(&self.arguments[position].value, &lent))
        })
    }

    fn is_a_computed_loan(&self, position: usize) -> bool {
        self.takes_mutably(position) && !self.stays_in_the_call(position)
    }

    fn places_lent_before(&self, position: usize) -> impl Iterator<Item = LoanPlace> {
        (self.arguments[..position].iter())
            .filter_map(ChangedRoot::place_of_new_loan)
            .filter_map(LoanPlace::of)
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
