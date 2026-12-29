use crate::diagnostic::{Diagnostic, DiagnosticCode, Diagnostics};
use crate::source::Span;
use crate::types::{ProgramDefinitions, TypedProgram};

pub(super) struct LaterRun<'r> {
    program: &'r TypedProgram,
    found: &'r Diagnostics,
    new_errors: Vec<&'r Diagnostic>,
    unused_new_errors: Vec<&'r Diagnostic>,
}

impl<'r> LaterRun<'r> {
    pub(super) fn new(
        found: &'r Diagnostics,
        new_errors: Vec<&'r Diagnostic>,
        program: &'r TypedProgram,
    ) -> Self {
        Self {
            program,
            found,
            unused_new_errors: new_errors.clone(),
            new_errors,
        }
    }

    pub(super) fn program(&self) -> &'r TypedProgram {
        self.program
    }

    pub(super) fn finds_again(&self, held: &Diagnostic) -> bool {
        (self.found.into_iter()).any(|error| error.reports_the_error_of(held))
    }

    pub(super) fn finds_the_edit_of(&self, held: &Diagnostic) -> bool {
        (self.new_errors.iter()).any(|error| Self::suggests_the_edits_of(error, held))
    }

    pub(super) fn finds_a_borrow_around(&self, held: &Diagnostic) -> bool {
        let is_a_borrow = |error: &Diagnostic| error.code() == Some(&DiagnosticCode::LOCAL_BORROW);
        let place = held.primary().span();
        is_a_borrow(held)
            && (self.new_errors.iter())
                .any(|error| is_a_borrow(error) && error.primary().span().contains(place))
    }

    fn suggests_the_edits_of(error: &Diagnostic, held: &Diagnostic) -> bool {
        let suggests_an_edit = held.helps().iter().any(|help| help.suggestion().is_some());
        suggests_an_edit && error.helps() == held.helps()
    }

    pub(super) fn use_up_new_error_near(&mut self, held: &Diagnostic) -> bool {
        let nearby = self.definitions_around(held.primary().span());
        let position = (self.unused_new_errors.iter()).position(|error| {
            let place = error.primary().span();
            error.code() == held.code() && nearby.iter().any(|near| near.contains(place))
        });
        position
            .map(|used| self.unused_new_errors.remove(used))
            .is_some()
    }

    fn definitions_around(&self, place: Span) -> Vec<Span> {
        (ProgramDefinitions::new(self.program).iter())
            .map(|definition| definition.span)
            .filter(|definition| definition.contains(place))
            .collect()
    }
}
