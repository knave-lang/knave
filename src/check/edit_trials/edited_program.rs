use crate::diagnostic::{Diagnostics, ProposedEdit};
use crate::expand::{AnnotatedProgram, LoneNames, Program};

pub(in crate::check) trait EditedProgram {
    fn takes_as_text(&self, edit: &ProposedEdit) -> bool;
    fn errors_with(&self, edits: &[&ProposedEdit]) -> Diagnostics;
}

pub(in crate::check) struct AnnotatedCopies<'p, Check> {
    program: &'p Program,
    errors_of: Check,
}

impl<'p, Check: Fn(&Program) -> Diagnostics> AnnotatedCopies<'p, Check> {
    pub(in crate::check) fn new(program: &'p Program, errors_of: Check) -> Self {
        Self { program, errors_of }
    }
}

impl<Check: Fn(&Program) -> Diagnostics> EditedProgram for AnnotatedCopies<'_, Check> {
    fn takes_as_text(&self, edit: &ProposedEdit) -> bool {
        let names = LoneNames::of(self.program);
        (edit.types().iter()).all(|(parameter, _)| names.include(*parameter))
    }

    fn errors_with(&self, edits: &[&ProposedEdit]) -> Diagnostics {
        let types = edits.iter().flat_map(|edit| edit.types().to_vec());
        (self.errors_of)(&AnnotatedProgram::with(types).of(self.program))
    }
}
