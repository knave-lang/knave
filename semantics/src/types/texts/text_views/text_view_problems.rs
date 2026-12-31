use crate::diagnostic::{Diagnostic, DiagnosticCode, Label};
use crate::source::Span;

pub struct TextViewProblems;

impl TextViewProblems {
    pub fn second_row(span: Span, first: Span) -> Diagnostic {
        Diagnostic::error(
            DiagnosticCode::SECOND_TEXT_VIEW,
            "a `text-view` already views this lent type",
            Label::new(span, "second row for the same lent type"),
        )
        .with_label(Label::new(first, "first row"))
        .with_help("remove this row")
    }

    pub fn no_lent_text(lent: Span) -> Diagnostic {
        Diagnostic::error(
            DiagnosticCode::TEXT_VIEW_OF_NO_LENT_TEXT,
            "a `text-view` row views only lent text",
            Label::new(lent, "this type is neither a reference to text nor a type whose one type argument is one"),
        )
        .with_help(
            "remove this row: the compiler views only a reference to text, such as `(ref (own str))`, alone or as the one type argument of a type",
        )
    }
}
