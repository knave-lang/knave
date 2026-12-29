use crate::diagnostic::{Diagnostic, DiagnosticCode, Label};
use crate::expand::shape::Shape;
use crate::reader::Form;
use crate::source::Span;

pub(super) struct LentClauseProblems;

impl LentClauseProblems {
    pub(super) fn repeated(shape: &Shape<'_>, clause: &Form) -> Diagnostic {
        shape.malformed_with_help(
            clause,
            "remove it: a `rust` form states one `lent` rendering",
        )
    }

    pub(super) fn mutable_borrow(text: Span) -> Diagnostic {
        Diagnostic::error(
            DiagnosticCode::CLAUSE_PASSES_ARGUMENTS_UNLIKE_TEMPLATE,
            "a `lent` rendering must be a shared borrow",
            Label::new(text, "this borrows mutably"),
        )
        .with_help("write `&` before the value, without `mut`")
    }
}
