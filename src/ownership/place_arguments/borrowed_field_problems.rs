use crate::diagnostic::{Diagnostic, DiagnosticCode, Label};
use crate::source::Span;

pub(in crate::ownership) struct BorrowedFieldProblems;

impl BorrowedFieldProblems {
    pub(in crate::ownership) fn changed_by_a_call(argument: Span) -> Diagnostic {
        Diagnostic::error(
            DiagnosticCode::INFERRED_MUT_OF_COPY,
            "a call cannot change a field behind a shared borrow",
            Label::new(argument, "this field is read through a borrow"),
        )
        .with_help("pass the field of the value itself, not of a borrow of it")
    }
}
