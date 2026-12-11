use super::unreadable_cause::UnreadableCause;
use super::use_form::UseForm;
use crate::diagnostic::{Diagnostic, DiagnosticCode, Label};
use crate::source::Span;

pub struct FormatProblems;

impl FormatProblems {
    pub fn unreadable_docstring_code(line: Span, cause: UnreadableCause) -> Diagnostic {
        Diagnostic::warning(
            DiagnosticCode::UNREADABLE_DOCSTRING_CODE,
            "this docstring code does not read, so `fmt` leaves it as written",
            Label::new(line, "the code from this line on does not read as forms"),
        )
        .with_help(match cause {
            UnreadableCause::Code => {
                "close each list and string, or name the code's language after the fence's backticks, as in ```rust"
            }
            UnreadableCause::ShallowResult => {
                "indent the result's later lines deeper than the code, so they continue the result"
            }
        })
    }

    pub fn unknown_shape_module(use_form: &UseForm) -> Diagnostic {
        Diagnostic::warning(
            DiagnosticCode::UNKNOWN_SHAPE_MODULE,
            format!(
                "cannot find module `{}`, so `fmt` lays out its macros as calls",
                use_form.module
            ),
            Label::new(use_form.path_span, "no module with this path"),
        )
        .with_help(
            "in a project, `fmt` finds a module as `knave check` does; outside one, it searches the file's directory and its parents",
        )
    }
}
