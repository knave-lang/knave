use crate::diagnostic::{Diagnostic, Diagnostics};
use crate::source::Span;

#[derive(Debug)]
pub(super) struct KeptValueReport {
    pub(super) argument: Span,
    pub(super) diagnostic: Diagnostic,
}

impl KeptValueReport {
    fn repeats(&self, earlier: &Self) -> bool {
        self.argument == earlier.argument
            || self.diagnostic.primary().span() == earlier.diagnostic.primary().span()
    }
}

#[derive(Debug, Default)]
pub struct KeptValueReports(Vec<KeptValueReport>);

impl KeptValueReports {
    pub(super) fn new(reports: Vec<KeptValueReport>) -> Self {
        Self(reports)
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn followed_by(mut self, later: Self) -> Self {
        let mut unknown = later.0;
        unknown.retain(|report| !self.0.iter().any(|earlier| report.repeats(earlier)));
        self.0.extend(unknown);
        self
    }

    pub fn joined_to(self, mut found: Diagnostics) -> Diagnostics {
        let reports: Diagnostics = self.0.into_iter().map(|report| report.diagnostic).collect();
        found.extend(reports.distinct());
        found
    }
}

#[cfg(test)]
mod tests {
    use super::{KeptValueReport, KeptValueReports};
    use crate::diagnostic::{Diagnostic, DiagnosticCode, Diagnostics, Label};
    use crate::source::{SourceId, Span};

    struct ReportsFixture;

    impl ReportsFixture {
        fn span(start: usize) -> Span {
            Span::new(SourceId::new(0), start..start + 1)
        }

        fn one(argument: usize, label: usize, title: &str) -> KeptValueReports {
            let label = Label::new(Self::span(label), "here");
            KeptValueReports::new(vec![KeptValueReport {
                argument: Self::span(argument),
                diagnostic: Diagnostic::error(
                    DiagnosticCode::KEPT_TEMPORARY_ARGUMENT,
                    title,
                    label,
                ),
            }])
        }

        fn titles(reports: KeptValueReports) -> Vec<String> {
            let joined = reports.joined_to(Diagnostics::default());
            (joined.in_source_order().into_iter())
                .map(|diagnostic| diagnostic.title().to_string())
                .collect()
        }
    }

    #[test]
    fn a_report_stays_when_a_later_run_finds_nothing() {
        let kept = ReportsFixture::one(0, 0, "first").followed_by(KeptValueReports::default());
        assert_eq!(ReportsFixture::titles(kept), ["first"]);
    }

    #[test]
    fn a_later_run_adds_the_report_of_another_argument() {
        let later = ReportsFixture::one(1, 1, "second");
        let kept = ReportsFixture::one(0, 0, "first").followed_by(later);
        assert_eq!(ReportsFixture::titles(kept), ["first", "second"]);
    }

    #[test]
    fn a_later_label_for_the_same_argument_adds_no_report() {
        let later = ReportsFixture::one(0, 1, "moved label");
        let kept = ReportsFixture::one(0, 0, "first").followed_by(later);
        assert_eq!(ReportsFixture::titles(kept), ["first"]);
    }

    #[test]
    fn a_later_argument_that_keeps_the_same_value_adds_no_report() {
        let later = ReportsFixture::one(1, 0, "other call");
        let kept = ReportsFixture::one(0, 0, "first").followed_by(later);
        assert_eq!(ReportsFixture::titles(kept), ["first"]);
    }
}
