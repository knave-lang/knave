use crate::diagnostic::{Diagnostic, DiagnosticCode, Label};
use crate::source::Span;
use crate::types::ParameterCopy;

pub struct EmitProblems;

impl EmitProblems {
    pub fn uncapturable_changed_parameter(copy: ParameterCopy, span: Span) -> Diagnostic {
        let param = copy.name();
        Diagnostic::error(
            DiagnosticCode::UNCAPTURABLE_CHANGED_COPY,
            format!("the result cannot leave out the borrow of `{param}`"),
            Label::new(span, format!("a `set!` makes `{param}` a `mut` borrow")),
        )
        .with_note(
            "the result is a closure or an iterator, and a parameter takes a function or an iterator, so Rust ties the result to every borrow the function takes",
        )
        .with_help(format!(
            "to change only this function's copy, wrap the body in `(let ({param} {copy}) ...)`"
        ))
    }

    pub fn missing_main(span: Span) -> Diagnostic {
        Diagnostic::error(
            DiagnosticCode::MISSING_MAIN,
            "the entry file has no `main` function",
            Label::new(span, "a program starts at `main`"),
        )
        .with_help("add `(def main (fn () ...))` to the file you build")
    }

    pub fn name_collision(
        rust_name: &str,
        first: &str,
        second: &str,
        span: Span,
        other: Option<Span>,
    ) -> Diagnostic {
        let diagnostic = Diagnostic::error(
            DiagnosticCode::NAME_COLLISION,
            format!("`{first}` and `{second}` both become `{rust_name}` in Rust"),
            Label::new(span, format!("this becomes `{rust_name}`")),
        )
        .with_help("rename one of them");
        match other {
            Some(other) => diagnostic.with_label(Label::new(
                other,
                format!("this also becomes `{rust_name}`"),
            )),
            None => diagnostic,
        }
    }

    pub fn bad_template(problem: &str, span: Span) -> Diagnostic {
        Diagnostic::error(
            DiagnosticCode::BAD_TEMPLATE,
            format!("invalid Rust template: {problem}"),
            Label::new(span, "in this template"),
        )
    }
}
