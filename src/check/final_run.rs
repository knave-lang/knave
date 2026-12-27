mod final_errors;

pub(super) use final_errors::FinalErrors;

use rustc_hash::FxHashSet;

use crate::diagnostic::Diagnostics;
use crate::source::Span;
use crate::types::{ReturnedTemporaryBorrows, TypedProgram, UnreachedBodies};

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
        let returned = self.take_reported_borrows();
        FinalErrors::new(returned, self.typed).judged_by(|mut doubted| {
            let found = with_every_function_reached().map_or_else(
                |_| FxHashSet::default(),
                |reached| Self::new(reached).borrowed_temporaries(),
            );
            doubted.retain(|borrow| found.contains(&borrow.primary().span()));
            doubted
        })
    }

    fn take_reported_borrows(&mut self) -> Diagnostics {
        let ReturnedTemporaryBorrows {
            of_moved_parts: mut reported,
            of_other_parts: mut reached,
        } = std::mem::take(&mut self.typed.ownership.returned_temporaries);
        UnreachedBodies::of(&self.typed).take_errors_from(&mut reached);
        reported.extend(reached);
        reported
    }

    fn borrowed_temporaries(&self) -> FxHashSet<Span> {
        let returned = &self.typed.ownership.returned_temporaries;
        (returned.of_moved_parts.into_iter())
            .chain(&returned.of_other_parts)
            .map(|borrow| borrow.primary().span())
            .collect()
    }
}
