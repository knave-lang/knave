use super::final_errors::FinalErrors;
use crate::diagnostic::Diagnostics;
use crate::types::{TypedProgram, UnreachedBodies};

pub(super) struct FinalRun {
    typed: TypedProgram,
}

impl FinalRun {
    pub(super) fn new(typed: TypedProgram) -> Self {
        Self { typed }
    }

    pub(super) fn judged_by(
        mut self,
        with_every_function_reached: impl FnOnce() -> Result<TypedProgram, Diagnostics>,
    ) -> Result<TypedProgram, Diagnostics> {
        let unreached = UnreachedBodies::of(&self.typed);
        let returned = self.take_returned_temporaries(&unreached);
        FinalErrors::new(returned, self.typed).judged_by(|| {
            let mut reached = Self::new(with_every_function_reached()?);
            reached
                .take_returned_temporaries(&unreached)
                .into_result(reached.typed)
        })
    }

    fn take_returned_temporaries(&mut self, unreached: &UnreachedBodies) -> Diagnostics {
        let returned = std::mem::take(&mut self.typed.ownership.returned_temporaries);
        let mut errors = returned.of_open_types;
        unreached.take_errors_from(&mut errors);
        errors.extend(returned.of_known_types);
        errors
    }
}
