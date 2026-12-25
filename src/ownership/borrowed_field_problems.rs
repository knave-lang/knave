use super::change_site::ChangeSite;
use crate::diagnostic::{Diagnostic, DiagnosticCode, Label};
use crate::source::Span;

pub(super) struct BorrowedFieldProblems;

impl BorrowedFieldProblems {
    pub(super) fn changed_by_a_call(argument: Span, change: Option<ChangeSite>) -> Diagnostic {
        let diagnostic = Diagnostic::error(
            DiagnosticCode::INFERRED_MUT_OF_COPY,
            "a call cannot change a field behind a shared borrow",
            Label::new(argument, "this field is read through a borrow"),
        );
        ChangeSite::label_in(diagnostic, change)
            .with_help("pass the field of the value itself, not of a borrow of it")
    }
}
