use crate::diagnostic::{Diagnostic, DiagnosticCode, Diagnostics, Label, LabelMark};
use crate::source::Span;

pub struct LabeledSpans(Vec<Span>);

impl LabeledSpans {
    pub fn of(diagnostics: &Diagnostics) -> Self {
        Self::of_reports(diagnostics.into_iter())
    }

    pub fn of_both(first: &Diagnostics, second: &Diagnostics) -> Self {
        Self::of_reports(first.into_iter().chain(second))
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
                .flat_map(Diagnostic::labels)
                .filter(|label| !label.marks(LabelMark::Cause))
                .map(Label::span)
                .collect(),
        )
    }

    pub fn labels(&self, span: Span) -> bool {
        self.0.contains(&span)
    }

    pub fn are_within(&self, span: Span) -> bool {
        self.0.iter().any(|label| span.contains(*label))
    }

    pub fn cover_any(&self, spans: &[Span]) -> bool {
        self.0
            .iter()
            .any(|label| spans.iter().any(|span| label.contains(*span)))
    }
}

#[cfg(test)]
mod tests {
    use super::LabeledSpans;
    use crate::diagnostic::{Diagnostic, DiagnosticCode, Diagnostics, Label};
    use crate::source::{SourceId, Span};

    #[test]
    fn a_label_at_a_cause_covers_no_span() {
        let span = |start: usize| Span::new(SourceId::new(0), start..start + 1);
        let mut diagnostics = Diagnostics::default();
        diagnostics.push(
            Diagnostic::error(
                DiagnosticCode::USE_AFTER_MOVE,
                "moved",
                Label::new(span(1), "used"),
            )
            .with_label(Label::new(span(3), "moved"))
            .with_label(Label::at_cause(span(5), "owned")),
        );
        let labeled = LabeledSpans::of(&diagnostics);
        assert!(labeled.cover_any(&[span(1)]) && labeled.cover_any(&[span(3)]));
        assert!(!labeled.cover_any(&[span(5)]));
    }
}
