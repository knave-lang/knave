use crate::diagnostic::Diagnostics;
use crate::types::{TypedProgram, UnreachedBodies};

pub(super) struct FinalErrors {
    unreached: UnreachedBodies,
    errors: Diagnostics,
}

impl FinalErrors {
    pub(super) fn new(errors: Diagnostics, typed: &TypedProgram) -> Self {
        Self {
            unreached: UnreachedBodies::of(typed),
            errors,
        }
    }

    pub(super) fn judged_by(
        mut self,
        with_every_function_reached: impl FnOnce() -> Diagnostics,
    ) -> Diagnostics {
        let doubted = self.unreached.take_errors_from(&mut self.errors);
        if !doubted.is_empty() {
            let mut found = with_every_function_reached();
            (self.errors).extend(self.unreached.take_errors_from(&mut found));
        }
        self.errors
    }
}
