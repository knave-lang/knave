use crate::diagnostic::{Diagnostic, DiagnosticCode, Label};
use crate::source::Span;

pub struct GitFetchProblems;

impl GitFetchProblems {
    pub fn unavailable(name: &str, span: Span, reason: &str) -> Diagnostic {
        Self::unfetched(name, span, format!("git says: {reason}"))
    }

    pub fn silent(name: &str, span: Span, seconds: u64) -> Diagnostic {
        Self::unfetched(
            name,
            span,
            format!("git showed no progress for {seconds} seconds, so the clone stopped"),
        )
    }

    fn unfetched(name: &str, span: Span, note: String) -> Diagnostic {
        Diagnostic::error(
            DiagnosticCode::GIT_LIBRARY_UNAVAILABLE,
            format!("cannot fetch git library `{name}`"),
            Label::new(span, "this library's commit could not be checked out"),
        )
        .with_note(note)
        .with_help("check the library's `:git` and `:rev`, and that the repository is reachable")
    }
}
