use super::argument_scope::ArgumentScope;
use super::given_function::GivenFunction;
use super::lending_arguments::LendingArguments;
use crate::ownership::{ConflictingArguments, ReceiverLoan};
use crate::types::{PassedCall, TypedProgram};

pub(super) struct EarlyArguments {
    positions: Vec<usize>,
    scope: ArgumentScope,
}

impl EarlyArguments {
    pub(super) fn none() -> Self {
        Self::new(Vec::new(), ArgumentScope::Block)
    }

    pub(super) fn of_plain_call(positions: Vec<usize>) -> Self {
        Self::new(positions, ArgumentScope::Block)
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
        let movable: Vec<usize> = conflicts.movable_beside(&[]).collect();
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

    pub(super) fn part_a_function_from_its_locals(
        &self,
        program: &TypedProgram,
        call: PassedCall,
    ) -> bool {
        let given = GivenFunction::new(program);
        (self.positions.iter())
            .any(|position| given.uses_a_local_of_its_statements(&call.arguments[*position].value))
    }

    pub(super) fn include(&self, position: usize) -> bool {
        self.positions.contains(&position)
    }

    pub(super) fn scope(&self) -> ArgumentScope {
        self.scope
    }
}
