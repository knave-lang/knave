use crate::diagnostic::{Diagnostic, DiagnosticCode, Label};
use crate::source::Span;
use crate::types::pasted_type::PastedType;

pub struct NamedFunctionProblems;

impl NamedFunctionProblems {
    pub fn cannot_infer(definition: &str, open_type: &PastedType, span: Span) -> Diagnostic {
        Diagnostic::error(
            DiagnosticCode::CANNOT_INFER,
            "type annotations needed",
            Label::new(
                span,
                format!("cannot infer the type `{open_type}` of this function"),
            ),
        )
        .with_help(format!(
            "write a `type` signature, such as `(type {definition} {open_type})`, and replace each `_` with a type"
        ))
    }
}
