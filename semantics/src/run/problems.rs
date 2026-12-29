mod uninterpreted_form;

use crate::diagnostic::{Diagnostic, DiagnosticCode, Label};
use crate::language::Language;
use crate::source::Span;

pub use uninterpreted_form::UninterpretedForm;

pub struct RunProblems;

impl RunProblems {
    pub fn uninterpreted(form: UninterpretedForm, span: Span) -> Diagnostic {
        Self::compilable(form.title(), span)
    }

    pub fn main_parameter(span: Span) -> Diagnostic {
        Self::refused(UninterpretedForm::MAIN_PARAMETER.title(), span)
            .with_help("remove the parameter from `main`")
    }

    pub fn unknown_native(name: &str, span: Span) -> Diagnostic {
        Self::compilable(format!("the interpreter has no native `{name}`"), span)
    }

    pub fn native_of_other_types(name: &str, span: Span) -> Diagnostic {
        Self::compilable(
            format!("the interpreter's native `{name}` does not take these types"),
            span,
        )
    }

    pub fn native_of_other_template(name: &str, span: Span) -> Diagnostic {
        Self::compilable(
            format!("the interpreter's native `{name}` does not match this Rust template"),
            span,
        )
    }

    fn compilable(title: String, span: Span) -> Diagnostic {
        Self::refused(title, span).with_help(format!(
            "compile the program instead, with `{} run`",
            Language::NAME
        ))
    }

    fn refused(title: String, span: Span) -> Diagnostic {
        Diagnostic::error(
            DiagnosticCode::UNINTERPRETED_FORM,
            title,
            Label::new(span, "the program reaches it here"),
        )
    }
}
