use crate::types::{PassedCall, TypedArgument};

#[derive(Clone, Copy)]
pub(super) struct StoredArgument<'e> {
    pub call: PassedCall<'e>,
    pub changed: usize,
    pub position: usize,
}

impl<'e> StoredArgument<'e> {
    pub(super) fn argument(&self) -> &'e TypedArgument {
        &self.call.arguments[self.position]
    }
}
