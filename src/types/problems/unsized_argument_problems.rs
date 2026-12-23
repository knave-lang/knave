use crate::diagnostic::{Diagnostic, DiagnosticCode, Label};
use crate::source::Span;

pub(in crate::types) struct UnsizedArgumentProblems<'a> {
    holder: &'a str,
}

impl<'a> UnsizedArgumentProblems<'a> {
    pub(in crate::types) fn new(holder: &'a str) -> Self {
        Self { holder }
    }

    pub(in crate::types) fn text(&self, span: Span) -> Diagnostic {
        self.problem("`str`", span)
            .with_help("write `string` for owned text, or `(ref str)` for borrowed text")
    }

    pub(in crate::types) fn slice(&self, span: Span) -> Diagnostic {
        self.problem("a slice", span)
            .with_help("write `(vec ...)` to own the items, or `(ref (slice ...))` to borrow them")
    }

    fn problem(&self, held: &str, span: Span) -> Diagnostic {
        Diagnostic::error(
            DiagnosticCode::UNSIZED_TYPE_ARGUMENT,
            format!(
                "{held} has no size, so `{}` cannot hold it here",
                self.holder
            ),
            Label::new(span, "this type has no size of its own"),
        )
    }
}
