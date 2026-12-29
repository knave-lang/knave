use super::refused_runs::RefusedRuns;
use crate::diagnostic::Diagnostics;
use crate::types::{TypedProgram, UnreachedBodies};

pub(super) struct FinalErrors {
    typed: TypedProgram,
    unreached: UnreachedBodies,
    errors: Diagnostics,
}

impl FinalErrors {
    pub(super) fn new(errors: Diagnostics, typed: TypedProgram) -> Self {
        Self {
            unreached: UnreachedBodies::of(&typed),
            typed,
            errors,
        }
    }

    pub(super) fn judged_by(
        mut self,
        with_every_function_reached: impl FnOnce() -> Result<TypedProgram, RefusedRuns>,
    ) -> Result<TypedProgram, RefusedRuns> {
        let doubted = self.unreached.take_errors_from(&mut self.errors);
        if !doubted.is_empty()
            && let Err(refused) = with_every_function_reached()
        {
            let standing = self.standing_errors(doubted, refused);
            self.errors.extend(standing);
        }
        self.into_result()
    }

    fn standing_errors(&self, doubted: Diagnostics, refused: RefusedRuns) -> Diagnostics {
        let mut found = refused.diagnostics().clone();
        let confirmed = self.unreached.take_errors_from(&mut found);
        match refused {
            RefusedRuns::Typing(_) if confirmed.has_errors() => doubted,
            _ => confirmed,
        }
    }

    fn into_result(mut self) -> Result<TypedProgram, RefusedRuns> {
        if self.errors.is_empty() {
            return Ok(self.typed);
        }
        self.errors.extend(self.typed.warnings);
        Err(RefusedRuns::Ownership(self.errors))
    }
}
