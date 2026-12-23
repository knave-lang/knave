use crate::types::{PassedCall, Type, TypedArgument, TypedExpr};

#[derive(Clone, Copy)]
pub(super) struct StoredArgument<'e> {
    call: PassedCall<'e>,
    position: usize,
    changed: usize,
}

impl<'e> StoredArgument<'e> {
    pub(super) fn new(call: PassedCall<'e>, position: usize, changed: usize) -> Self {
        Self {
            call,
            position,
            changed,
        }
    }

    pub(super) fn argument(&self) -> &'e TypedArgument {
        &self.call.arguments[self.position]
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
