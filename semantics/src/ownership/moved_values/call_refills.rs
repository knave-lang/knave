use std::cell::OnceCell;

use super::MovedValues;
use super::refill_search::{FoundRefills, RefillSearch};
use crate::ownership::deferred_closure_locals::ClosureLocals;
use crate::types::{PassedCall, TypedArgument, TypedLambda};

pub(in crate::ownership) struct CallRefills<'e> {
    first_values: &'e [TypedArgument],
    body: &'e TypedLambda,
    locals: ClosureLocals,
    by_first_values: OnceCell<FoundRefills<'e>>,
    by_body: OnceCell<FoundRefills<'e>>,
}

impl<'e> CallRefills<'e> {
    pub(in crate::ownership) fn new(
        call: &PassedCall<'e>,
        body: &'e TypedLambda,
        locals: ClosureLocals,
    ) -> Self {
        Self {
            first_values: call.arguments,
            body,
            locals,
            by_first_values: OnceCell::new(),
            by_body: OnceCell::new(),
        }
    }

    pub(in crate::ownership) fn before_first_values(&self, before: MovedValues) -> MovedValues {
        self.without_moves_ended_by_body(before)
    }

    pub(in crate::ownership) fn before_body(&self, before: MovedValues) -> MovedValues {
        if before.is_empty() {
            return before;
        }
        self.by_first_values().end_moves(before)
    }

    pub(in crate::ownership) fn after_call(
        &self,
        after_first_values: MovedValues,
        after_body: MovedValues,
    ) -> MovedValues {
        let mut moved = self.without_unread_moves(after_body);
        moved.merge(self.without_moves_ended_by_body(after_first_values));
        moved
    }

    fn without_moves_ended_by_body(&self, moved: MovedValues) -> MovedValues {
        if moved.is_empty() {
            return moved;
        }
        self.by_body().end_moves(moved)
    }

    fn without_unread_moves(&self, moved: MovedValues) -> MovedValues {
        if moved.is_empty() {
            return moved;
        }
        self.by_first_values().end_unread_moves(moved)
    }

    fn by_first_values(&self) -> &FoundRefills<'e> {
        self.by_first_values.get_or_init(|| {
            let first_values = self.first_values.iter().map(|argument| &argument.value);
            RefillSearch::new(&self.locals).among(first_values)
        })
    }

    fn by_body(&self) -> &FoundRefills<'e> {
        self.by_body
            .get_or_init(|| RefillSearch::new(&self.locals).among(self.body.body.expressions()))
    }
}
