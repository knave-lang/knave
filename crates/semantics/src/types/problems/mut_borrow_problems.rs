use crate::diagnostic::{Diagnostic, DiagnosticCode, Help, Label};
use crate::source::Span;

pub struct MutBorrowProblems;

impl MutBorrowProblems {
    pub fn mut_borrow_of_copy(span: Span, place: Option<String>) -> Diagnostic {
        let help = match place {
            Some(place) => format!("pass the field as a place: `{place}`"),
            None => "pass a local or a field, because a call returns a copy".to_string(),
        };
        Diagnostic::error(
            DiagnosticCode::MUT_BORROW_OF_COPY,
            "this argument is a copy, so changing it changes nothing",
            Label::new(span, "this is a copy, not a place"),
        )
        .with_help(help)
    }

    pub fn written_mut_beside_copy(written_mut: Span, place: Span, copy: Span) -> Diagnostic {
        Diagnostic::error(
            DiagnosticCode::MUT_BORROW_OF_COPY,
            "a copy shares the type of this `mut` argument, so changing it changes nothing",
            Label::new(
                written_mut,
                "this `mut` makes each argument of its type a `mut` borrow",
            ),
        )
        .with_label(Label::new(copy, "this is a copy, not a place"))
        .with_help(Help::quoting(
            format!("pass `{}` without `mut`", Help::QUOTED_FORM),
            place,
        ))
    }
}
