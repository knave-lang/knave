use super::passed_argument::PassedArgument;
use crate::types::{PassedCall, Type, TypedExpr};

#[derive(Clone, Copy)]
pub(super) struct StoredArgument<'e> {
    call: PassedCall<'e>,
    argument: PassedArgument<'e>,
    position: usize,
    changed: usize,
}

impl<'e> StoredArgument<'e> {
    pub(super) fn new(call: PassedCall<'e>, position: usize, changed: usize) -> Option<Self> {
        Some(Self {
            call,
            argument: PassedArgument::in_call(call, position)?,
            position,
            changed,
        })
    }

    pub(super) fn argument(&self) -> PassedArgument<'e> {
        self.argument
    }

    pub(super) fn callee(&self) -> &'e TypedExpr {
        self.call.callee
    }

    pub(super) fn position(&self) -> usize {
        self.position
    }

    pub(super) fn target_among<'t>(&self, parameters: &'t [Type]) -> Option<&'t Type> {
        parameters.get(self.changed)
    }
}
