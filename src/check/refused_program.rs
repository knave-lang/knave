use crate::diagnostic::Diagnostics;
use crate::types::{TypedProgram, UnreachedBodies};

pub(super) struct RefusedProgram {
    refusal: Diagnostics,
    unreached: UnreachedBodies,
}

impl RefusedProgram {
    pub(super) fn new(refusal: Diagnostics, unreached: UnreachedBodies) -> Self {
        Self { refusal, unreached }
    }

    pub(super) fn judged_by(
        self,
        with_every_function_reached: impl FnOnce() -> Result<TypedProgram, Diagnostics>,
    ) -> Result<TypedProgram, Diagnostics> {
        if self.unreached.hold_every_error(&self.refusal) {
            return with_every_function_reached().map_err(|_| self.refusal);
        }
        Err(self.refusal)
    }
}
