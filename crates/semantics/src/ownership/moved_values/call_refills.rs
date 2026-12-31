use std::cell::OnceCell;

use super::MovedValues;
use super::immediate_call::ImmediateCall;
use super::refill_search::{FoundRefills, RefillSearch};
use crate::ownership::deferred_closure_locals::ClosureLocals;
use crate::types::{TypedArgument, TypedLambda};

pub(in crate::ownership) struct CallRefills<'c, 'e> {
    call: &'c ImmediateCall<'e>,
    locals: ClosureLocals,
    by_first_values: OnceCell<FoundRefills<'e>>,
    by_body: OnceCell<FoundRefills<'e>>,
}

impl<'c, 'e> CallRefills<'c, 'e> {
    pub(in crate::ownership) fn new(call: &'c ImmediateCall<'e>, locals: ClosureLocals) -> Self {
        Self {
            call,
            locals,
            by_first_values: OnceCell::new(),
            by_body: OnceCell::new(),
        }
    }

    pub(in crate::ownership) fn before_first_values(
        &self,
        before_call: MovedValues,
    ) -> MovedValues {
        self.without_moves_ended_by_body_sets(before_call)
    }

    pub(in crate::ownership) fn before_body(
        &self,
        before_call: MovedValues,
        moves_of_captures: impl Fn(&TypedLambda) -> MovedValues,
    ) -> MovedValues {
        let mut before_body = self.without_moves_ended_by_first_value_sets(before_call);
        for (closure, later) in self.call.closures_and_later_first_values() {
            let captured = moves_of_captures(closure);
            before_body.merge(self.without_moves_ended_by_sets_in(later, captured));
        }
        before_body
    }

    pub(in crate::ownership) fn after_call(
        &self,
        after_first_values: MovedValues,
        after_body: MovedValues,
    ) -> MovedValues {
        let mut moved = self.without_moves_ended_by_first_value_sets_unless_read_before(after_body);
        moved.merge(self.without_moves_ended_by_body_sets(after_first_values));
        moved
    }

    fn without_moves_ended_by_body_sets(&self, moved: MovedValues) -> MovedValues {
        Self::unless_empty(moved, |moved| self.by_body().end_moves(moved))
    }

    fn without_moves_ended_by_first_value_sets(&self, moved: MovedValues) -> MovedValues {
        Self::unless_empty(moved, |moved| self.by_first_values().end_moves(moved))
    }

    fn without_moves_ended_by_first_value_sets_unless_read_before(
        &self,
        moved: MovedValues,
    ) -> MovedValues {
        Self::unless_empty(moved, |moved| {
            (self.by_first_values()).end_moves_unless_read_before_set(moved)
        })
    }

    fn without_moves_ended_by_sets_in(
        &self,
        first_values: &'e [TypedArgument],
        moved: MovedValues,
    ) -> MovedValues {
        Self::unless_empty(moved, |moved| self.among(first_values).end_moves(moved))
    }

    fn unless_empty(
        moved: MovedValues,
        end_moves: impl FnOnce(MovedValues) -> MovedValues,
    ) -> MovedValues {
        if moved.is_empty() {
            moved
        } else {
            end_moves(moved)
        }
    }

    fn by_first_values(&self) -> &FoundRefills<'e> {
        (self.by_first_values).get_or_init(|| self.among(self.call.passed.arguments))
    }

    fn by_body(&self) -> &FoundRefills<'e> {
        self.by_body.get_or_init(|| {
            RefillSearch::new(&self.locals).among(self.call.lambda.body.expressions())
        })
    }

    fn among(&self, first_values: &'e [TypedArgument]) -> FoundRefills<'e> {
        let values = first_values.iter().map(|first_value| &first_value.value);
        RefillSearch::new(&self.locals).among(values)
    }
}
