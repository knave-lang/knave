use crate::core::BindingId;
use crate::ownership::ChangedLocals;
use crate::types::{Borrow, ChangedRoot, Type, TypedArgument, TypedExpr};

pub struct ConflictingArguments<'a> {
    parameters: &'a [Type],
    arguments: &'a [TypedArgument],
}

impl<'a> ConflictingArguments<'a> {
    pub fn of(callee: &'a TypedExpr, arguments: &'a [TypedArgument]) -> Self {
        Self {
            parameters: callee.ty.parameters().unwrap_or_default(),
            arguments,
        }
    }

    pub fn last(&self) -> Option<usize> {
        self.last_mentioning_a_lent_place()
            .max(self.last_changing_a_passed_on_place())
    }

    pub fn takes_mutably(&self, position: usize) -> bool {
        let argument = &self.arguments[position];
        ChangedRoot::takes_new_loan(argument)
            || ChangedRoot::lends_mutably(argument, self.parameters.get(position))
    }

    fn last_mentioning_a_lent_place(&self) -> Option<usize> {
        let lent: Vec<BindingId> = self
            .arguments
            .iter()
            .filter_map(ChangedRoot::of_new_loan)
            .collect();
        self.arguments.iter().rposition(|argument| {
            !ChangedRoot::takes_new_loan(argument)
                && lent
                    .iter()
                    .any(|binding| argument.value.mentions_local(*binding))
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
        (0..self.arguments.len())
            .filter(|&position| self.arguments[position].borrow == Borrow::Reborrow)
            .filter(|&position| self.takes_mutably(position))
            .filter_map(|position| Some((position, self.arguments[position].value.place_root()?)))
            .collect()
    }
}
