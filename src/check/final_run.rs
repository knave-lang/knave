use super::final_errors::FinalErrors;
use crate::diagnostic::Diagnostics;
use crate::types::TypedProgram;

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
        let returned = self.take_returned_temporaries();
        FinalErrors::new(returned, self.typed).judged_by(|| {
            let mut reached = Self::new(with_every_function_reached()?);
            reached
                .take_returned_temporaries()
                .into_result(reached.typed)
        })
    }

    fn take_returned_temporaries(&mut self) -> Diagnostics {
        std::mem::take(&mut self.typed.ownership.returned_temporaries)
    }
}
