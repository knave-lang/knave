use crate::diagnostic::{Diagnostic, DiagnosticCode, Label};
use crate::source::Span;

pub struct DestructorProblems;

impl DestructorProblems {
    pub fn called(method: &str, span: Span) -> Diagnostic {
        Diagnostic::error(
            DiagnosticCode::DESTRUCTOR_CALL,
            format!("a program cannot call `{method}`"),
            Label::new(span, "this runs on its own when a value is dropped"),
        )
        .with_help("to drop a value early, end the `let` that binds it earlier")
    }
}
