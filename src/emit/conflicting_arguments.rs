use crate::core::BindingId;
use crate::types::{Borrow, PassedCall, Type, TypedArgument, TypedExpr};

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
        match self.arguments[position].borrow {
            Borrow::Mutable => true,
            Borrow::Reborrow => !matches!(self.parameters.get(position), Some(Type::Ref(..))),
            _ => false,
        }
    }

    fn last_mentioning_a_lent_place(&self) -> Option<usize> {
        let lent: Vec<BindingId> = self
            .arguments
            .iter()
            .filter(|argument| argument.borrow == Borrow::Mutable)
            .filter_map(|argument| argument.value.place_root())
            .collect();
        self.arguments.iter().rposition(|argument| {
            argument.borrow != Borrow::Mutable
                && lent
                    .iter()
                    .any(|binding| argument.value.mentions_local(*binding))
        })
    }

    fn last_changing_a_passed_on_place(&self) -> Option<usize> {
        let passed_on = self.places_passed_on_mutably();
        self.arguments
            .iter()
            .enumerate()
            .rposition(|(position, argument)| {
                passed_on.iter().any(|&(passed_at, binding)| {
                    passed_at < position && Self::changes(&argument.value, binding)
                })
            })
    }

    fn places_passed_on_mutably(&self) -> Vec<(usize, BindingId)> {
        (0..self.arguments.len())
            .filter(|&position| self.arguments[position].borrow == Borrow::Reborrow)
            .filter(|&position| self.takes_mutably(position))
            .filter_map(|position| Some((position, self.arguments[position].value.place_root()?)))
            .collect()
    }

    fn changes(expr: &TypedExpr, binding: BindingId) -> bool {
        PassedCall::of(expr).is_some_and(|call| Self::call_takes_mutably(&call, binding))
            || expr
                .children()
                .into_iter()
                .any(|child| Self::changes(child, binding))
    }

    fn call_takes_mutably(call: &PassedCall, binding: BindingId) -> bool {
        let inner = ConflictingArguments::of(call.callee, call.arguments);
        (0..call.arguments.len()).any(|position| {
            inner.takes_mutably(position)
                && call.arguments[position].value.place_root() == Some(binding)
        })
    }
}
