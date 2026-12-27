use super::argument_scope::ArgumentScope;
use super::lending_arguments::LendingArguments;
use crate::ownership::{ConflictingArguments, ReceiverLoan};
use crate::types::{PassedCall, TypedExprKind, TypedProgram};

pub(super) struct EarlyArguments {
    positions: Vec<usize>,
    scope: ArgumentScope,
}

impl EarlyArguments {
    pub(super) fn none() -> Self {
        Self::new(Vec::new(), ArgumentScope::Block)
    }

    pub(super) fn of_plain_call(call: PassedCall, last_conflict: usize) -> Self {
        let movable = ConflictingArguments::of(call).movable().collect();
        Self::new(Self::up_to(last_conflict, movable), ArgumentScope::Block)
    }

    pub(super) fn of_trait_call(
        program: &TypedProgram,
        call: PassedCall,
        receiver: ReceiverLoan,
    ) -> Self {
        let conflicts = ConflictingArguments::of_trait_method(call, receiver);
        let Some(last_conflict) = conflicts.last_behind_a_loan() else {
            return Self::none();
        };
        let movable: Vec<usize> = (conflicts.movable())
            .filter(|position| !Self::is_function_literal(call, *position))
            .collect();
        let conflicting = Self::up_to(last_conflict, movable.clone());
        if LendingArguments::new(program, call).need_a_match(&conflicting, &movable) {
            Self::new(movable, ArgumentScope::Match)
        } else {
            Self::new(conflicting, ArgumentScope::Block)
        }
    }

    fn new(positions: Vec<usize>, scope: ArgumentScope) -> Self {
        Self { positions, scope }
    }

    fn up_to(last_conflict: usize, mut positions: Vec<usize>) -> Vec<usize> {
        positions.retain(|position| *position <= last_conflict);
        positions
    }

    fn is_function_literal(call: PassedCall, position: usize) -> bool {
        matches!(call.arguments[position].value.kind, TypedExprKind::Fn(_))
    }

    pub(super) fn include(&self, position: usize) -> bool {
        self.positions.contains(&position)
    }

    pub(super) fn scope(&self) -> ArgumentScope {
        self.scope
    }
}
