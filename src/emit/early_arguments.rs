use super::argument_scope::ArgumentScope;
use crate::ownership::{ConflictingArguments, ReceiverLoan};
use crate::types::PassedCall;

pub(super) struct EarlyArguments {
    positions: Vec<usize>,
    scope: ArgumentScope,
}

impl EarlyArguments {
    pub(super) fn of_plain_call(positions: Vec<usize>) -> Self {
        Self::new(positions, ArgumentScope::Block)
    }

    pub(super) fn of_trait_call(call: PassedCall, receiver: ReceiverLoan) -> Self {
        let conflicts = ConflictingArguments::of_trait_method(call, receiver);
        let early = match conflicts.last_behind_a_loan() {
            Some(_) => conflicts.movable().collect(),
            None => Vec::new(),
        };
        Self::new(early, ArgumentScope::Match)
    }

    fn new(positions: Vec<usize>, scope: ArgumentScope) -> Self {
        Self { positions, scope }
    }

    pub(super) fn include(&self, position: usize) -> bool {
        self.positions.contains(&position)
    }

    pub(super) fn scope(&self) -> ArgumentScope {
        self.scope
    }
}
