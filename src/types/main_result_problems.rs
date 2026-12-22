use crate::diagnostic::{Diagnostic, DiagnosticCode, Label};
use crate::source::Span;

pub struct MainResultProblems;

impl MainResultProblems {
    pub fn returns_value(shown: &str, returned: Span) -> Diagnostic {
        let label = Label::new(returned, format!("this `{shown}` is returned from `main`"));
        Self::value_of_main(shown, label).with_help(
            "end the body of `main` with a print, such as `(println value)`, or return a `result`",
        )
    }

    pub fn names_function_of_value(shown: &str, function: &str, named: Span) -> Diagnostic {
        let label = Label::new(named, format!("`{function}` returns `{shown}`"));
        Self::value_of_main(shown, label).with_help(format!(
            "define `main` with `defn` and print the value that `{function}` returns, or name a function that returns `unit` or a `result`"
        ))
    }

    fn value_of_main(shown: &str, label: Label) -> Diagnostic {
        Diagnostic::error(
            DiagnosticCode::MAIN_RETURNS_VALUE,
            format!("`main` returns a value of type `{shown}`"),
            label,
        )
        .with_note("`main` returns `unit` or a `result`")
    }
}
