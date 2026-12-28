use super::argument_scope::ArgumentScope;
use super::lending_arguments::LendingArguments;
use crate::ownership::block_calls::EarlyPositions;
use crate::ownership::{ConflictingArguments, ReceiverLoan};
use crate::types::{PassedCall, TypedProgram};

#[derive(Default)]
pub(super) struct EarlyArguments {
    in_a_block: Vec<usize>,
    in_a_match: Vec<usize>,
}

impl EarlyArguments {
    pub(super) fn of_plain_call(lending: &LendingArguments, positions: EarlyPositions) -> Self {
        let kept: Vec<usize> = (positions.taken_mutably().iter().copied())
            .filter(|position| lending.drop_a_temporary_visibly(&[*position]))
            .collect();
        if lending.keep_a_broken_loan(&kept, positions.in_order()) {
            return Self::bound_in_a_block(positions.into_those_beside_a_loan());
        }
        let mut in_a_block = positions.in_order().to_vec();
        in_a_block.retain(|position| !kept.contains(position));
        Self {
            in_a_block,
            in_a_match: kept,
        }
    }

    pub(super) fn of_trait_call(
        program: &TypedProgram,
        call: PassedCall,
        receiver: ReceiverLoan,
    ) -> Self {
        let conflicts = ConflictingArguments::of_trait_method(call, receiver);
        let Some(last_conflict) = conflicts.last_behind_a_loan() else {
            return Self::default();
        };
        let movable: Vec<usize> = conflicts.movable_beside(&[]).collect();
        let conflicting = Self::up_to(last_conflict, movable.clone());
        if LendingArguments::new(program, call).need_a_match(&conflicting, &movable) {
            Self::bound_in_a_match(movable)
        } else {
            Self::bound_in_a_block(conflicting)
        }
    }

    fn bound_in_a_block(positions: Vec<usize>) -> Self {
        Self {
            in_a_block: positions,
            in_a_match: Vec::new(),
        }
    }

    fn bound_in_a_match(positions: Vec<usize>) -> Self {
        Self {
            in_a_block: Vec::new(),
            in_a_match: positions,
        }
    }

    fn up_to(last_conflict: usize, mut positions: Vec<usize>) -> Vec<usize> {
        positions.retain(|position| *position <= last_conflict);
        positions
    }

    pub(super) fn scope_of(&self, position: usize) -> Option<ArgumentScope> {
        if self.in_a_match.contains(&position) {
            Some(ArgumentScope::Match)
        } else {
            (self.in_a_block.contains(&position)).then_some(ArgumentScope::Block)
        }
    }

    pub(super) fn need_a_block(&self) -> bool {
        !self.in_a_block.is_empty()
    }
}
