use crate::core::BindingId;
use crate::types::{PositionTie, StoredLenders, TailCalls, TypedArgument, TypedLambda};

pub(super) struct ReassignedLenders<'a> {
    function: BindingId,
    lenders: &'a StoredLenders,
    tail_calls: TailCalls<'a>,
}

impl<'a> ReassignedLenders<'a> {
    pub(super) fn new(
        function: BindingId,
        lambda: &'a TypedLambda,
        lenders: &'a StoredLenders,
    ) -> Self {
        Self {
            function,
            lenders,
            tail_calls: TailCalls::of(Some(function), lambda),
        }
    }

    pub(super) fn include(&self, arguments: &[TypedArgument]) -> bool {
        self.tail_calls.include(arguments)
    }

    pub(super) fn next_values(&self) -> impl Iterator<Item = (&'a TypedArgument, PositionTie)> {
        (self.tail_calls.arguments().iter())
            .flat_map(|arguments| arguments.iter().enumerate())
            .map(|(position, next)| (next, self.tie_at(position)))
    }

    pub(super) fn next_values_at(
        &self,
        position: usize,
    ) -> impl Iterator<Item = &'a TypedArgument> {
        let calls = self.tail_calls.arguments().iter();
        calls.filter_map(move |arguments| arguments.get(position))
    }

    fn tie_at(&self, position: usize) -> PositionTie {
        match self.lenders.include(self.function, position) {
            true => PositionTie::HeldBeneath,
            false => PositionTie::Lent,
        }
    }
}
