use super::argument_places::KeptArgument;
use crate::diagnostic::{Diagnostic, Diagnostics};

#[derive(Debug)]
pub(super) struct KeptValueReport {
    pub(super) argument: KeptArgument,
    pub(super) diagnostic: Diagnostic,
}

#[derive(Debug, Default)]
pub struct KeptValueReports {
    reports: Vec<KeptValueReport>,
    returned_borrows: Vec<KeptArgument>,
}

impl KeptValueReports {
    pub(super) fn new(
        mut reports: Vec<KeptValueReport>,
        returned_borrows: Vec<KeptArgument>,
    ) -> Self {
        reports.retain(|report| !returned_borrows.contains(&report.argument));
        Self {
            reports,
            returned_borrows,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.reports.is_empty()
    }

    pub fn followed_by(mut self, later: Self) -> Self {
        let mut unknown = later.reports;
        unknown.retain(|report| !self.knows(report));
        self.reports.extend(unknown);
        self.returned_borrows.extend(later.returned_borrows);
        Self::new(self.reports, self.returned_borrows)
    }

    fn knows(&self, report: &KeptValueReport) -> bool {
        (self.reports.iter()).any(|known| known.argument == report.argument)
    }

    pub fn joined_to(self, mut found: Diagnostics) -> Diagnostics {
        let reports: Diagnostics = self
            .reports
            .into_iter()
            .map(|report| report.diagnostic)
            .collect();
        found.extend(reports.distinct());
        found
    }
}

#[cfg(test)]
mod tests {
    use super::{KeptArgument, KeptValueReport, KeptValueReports};
    use crate::diagnostic::{Diagnostic, DiagnosticCode, Diagnostics, Label};
    use crate::source::{SourceId, Span};

    struct ReportsFixture;

    impl ReportsFixture {
        fn kept_by(call: usize, title: &str) -> KeptValueReports {
            let label = Label::new(Span::new(SourceId::new(0), 0..1), "here");
            let report = KeptValueReport {
                argument: KeptArgument::of_call(call),
                diagnostic: Diagnostic::error(
                    DiagnosticCode::KEPT_TEMPORARY_ARGUMENT,
                    title,
                    label,
                ),
            };
            KeptValueReports::new(vec![report], Vec::new())
        }

        fn returned_by(call: usize) -> KeptValueReports {
            KeptValueReports::new(Vec::new(), vec![KeptArgument::of_call(call)])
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
        let kept = ReportsFixture::kept_by(0, "first").followed_by(KeptValueReports::default());
        assert_eq!(ReportsFixture::titles(kept), ["first"]);
    }

    #[test]
    fn a_later_run_adds_the_report_of_another_call_at_the_same_span() {
        let later = ReportsFixture::kept_by(1, "second");
        let kept = ReportsFixture::kept_by(0, "first").followed_by(later);
        assert_eq!(ReportsFixture::titles(kept), ["first", "second"]);
    }

    #[test]
    fn a_later_report_of_the_same_argument_adds_no_report() {
        let later = ReportsFixture::kept_by(0, "moved label");
        let kept = ReportsFixture::kept_by(0, "first").followed_by(later);
        assert_eq!(ReportsFixture::titles(kept), ["first"]);
    }

    #[test]
    fn a_later_returned_borrow_drops_only_the_report_of_its_value() {
        let kept = ReportsFixture::kept_by(0, "returned")
            .followed_by(ReportsFixture::kept_by(1, "kept"))
            .followed_by(ReportsFixture::returned_by(0));
        assert_eq!(ReportsFixture::titles(kept), ["kept"]);
    }
}
