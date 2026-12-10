use crate::diagnostic::{Diagnostic, DiagnosticCode, Diagnostics};
use crate::source::Span;

pub struct LabeledSpans(Vec<Span>);

impl LabeledSpans {
    pub fn of(diagnostics: &Diagnostics) -> Self {
        Self::of_reports(diagnostics.into_iter())
    }

    pub fn of_code(diagnostics: &Diagnostics, code: &DiagnosticCode) -> Self {
        Self::of_reports(
            diagnostics
                .into_iter()
                .filter(|diagnostic| diagnostic.code() == Some(code)),
        )
    }

    fn of_reports<'d>(diagnostics: impl Iterator<Item = &'d Diagnostic>) -> Self {
        Self(
            diagnostics
                .flat_map(|diagnostic| diagnostic.labels().map(|label| label.span()))
                .collect(),
        )
    }

    pub fn labels(&self, span: Span) -> bool {
        self.0.contains(&span)
    }

    pub fn cover_any(&self, spans: &[Span]) -> bool {
        self.0
            .iter()
            .any(|label| spans.iter().any(|span| label.contains(*span)))
    }
}
