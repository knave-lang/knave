use crate::core::BindingId;
use crate::types::{ChangedRoot, PassedCall, Type, TypedArgument, TypedExprKind};

pub(super) struct PlacedArguments<'c> {
    method: &'c Type,
    arguments: &'c [TypedArgument],
    lent: Option<BindingId>,
}

impl<'c> PlacedArguments<'c> {
    pub(super) fn new(call: PassedCall<'c>, lent: Option<BindingId>) -> Self {
        Self {
            method: &call.callee.ty,
            arguments: call.arguments,
            lent,
        }
    }

    pub(super) fn method(&self) -> &'c Type {
        self.method
    }

    pub(super) fn last_reader(&self) -> Option<usize> {
        let mut movable = self.movable().into_iter().rev();
        movable.find(|position| self.reads_the_receiver(*position))
    }

    pub(super) fn movable(&self) -> Vec<usize> {
        let behind_receiver = 1..self.arguments.len();
        behind_receiver
            .filter(|position| !self.stays(*position))
            .collect()
    }

    pub(super) fn is_computed(&self, position: usize) -> bool {
        !matches!(self.arguments[position].value.kind, TypedExprKind::Leaf(_))
    }

    fn stays(&self, position: usize) -> bool {
        let is_literal = matches!(self.arguments[position].value.kind, TypedExprKind::Fn(_));
        is_literal || self.is_changed_place(position)
    }

    fn is_changed_place(&self, position: usize) -> bool {
        let parameter = (self.method.parameters()).and_then(|types| types.get(position));
        ChangedRoot::place_changed_by(&self.arguments[position], parameter)
            .is_some_and(|place| place.place_root().is_some())
    }

    fn reads_the_receiver(&self, position: usize) -> bool {
        let value = &self.arguments[position].value;
        self.lent.is_some_and(|lent| value.mentions_local(lent))
    }
}
