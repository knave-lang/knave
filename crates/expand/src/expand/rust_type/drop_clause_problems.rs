use crate::diagnostic::{Diagnostic, DiagnosticCode, Label};
use crate::expand::shape::Shape;
use crate::reader::Form;
use crate::source::Span;

pub(super) struct DropClauseProblems;

impl DropClauseProblems {
    pub(super) fn outside_the_prelude(span: Span) -> Diagnostic {
        Diagnostic::error(
            DiagnosticCode::DROP_CLAUSE_OUTSIDE_PRELUDE,
            "only the prelude can state that a Rust type drops nothing",
            Label::new(span, "this clause states that the Rust type drops nothing"),
        )
        .with_help(
            "remove `(drop none)`: a type that names a Rust type may do something when dropped",
        )
    }

    pub(super) fn unknown_word(shape: &Shape<'_>, clause: &Form) -> Diagnostic {
        shape.malformed_with_help(
            clause,
            "remove it: the one drop clause is `(drop none)`, and only the prelude can write it",
        )
    }
}
