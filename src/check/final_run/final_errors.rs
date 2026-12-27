use crate::diagnostic::Diagnostics;
use crate::types::{TypedProgram, UnreachedBodies};

pub(in crate::check) struct FinalErrors {
    typed: TypedProgram,
    unreached: UnreachedBodies,
    errors: Diagnostics,
}

impl FinalErrors {
    pub(in crate::check) fn new(errors: Diagnostics, typed: TypedProgram) -> Self {
        Self {
            unreached: UnreachedBodies::of(&typed),
            typed,
            errors,
        }
    }

    pub(in crate::check) fn judged_by(
        mut self,
        with_every_function_reached: impl FnOnce(Diagnostics) -> Diagnostics,
    ) -> Result<TypedProgram, Diagnostics> {
        let doubted = self.unreached.take_errors_from(&mut self.errors);
        if !doubted.is_empty() {
            let mut found = with_every_function_reached(doubted);
            (self.errors).extend(self.unreached.take_errors_from(&mut found));
        }
        self.into_result()
    }

    fn into_result(mut self) -> Result<TypedProgram, Diagnostics> {
        if self.errors.is_empty() {
            return Ok(self.typed);
        }
        self.errors.extend(self.typed.warnings);
        Err(self.errors)
    }
}
