use crate::diagnostic::{Diagnostic, DiagnosticCode, Label};
use crate::source::Span;

pub(in crate::types) struct CaseProblems;

impl CaseProblems {
    pub(in crate::types) fn ambiguous(enums: &[String], span: Span) -> Diagnostic {
        Self::fits_each(enums, span).with_help("qualify one pattern with its enum's name")
    }

    pub(in crate::types) fn ambiguous_arm(
        enums: &[String],
        qualified: &str,
        span: Span,
    ) -> Diagnostic {
        Self::fits_each(enums, span).with_help(format!(
            "qualify one pattern with its enum's name, as in `({qualified} ...)`"
        ))
    }

    fn fits_each(enums: &[String], span: Span) -> Diagnostic {
        let quoted: Vec<String> = enums.iter().map(|name| format!("`{name}`")).collect();
        Diagnostic::error(
            DiagnosticCode::AMBIGUOUS_CASE,
            "cannot tell which enum this pattern matches",
            Label::new(span, "this case name fits more than one enum"),
        )
        .with_note(format!("this case name fits {}", quoted.join(" and ")))
    }
}
