use crate::diagnostic::{Diagnostic, Diagnostics};
use crate::source::Span;

struct OpenReport {
    reads: Vec<Span>,
    diagnostic: Diagnostic,
}

#[derive(Default)]
pub(super) struct OpenReports {
    reports: Vec<OpenReport>,
}

impl OpenReports {
    pub(super) fn push(&mut self, reads: Vec<Span>, diagnostic: Diagnostic) {
        self.reports.push(OpenReport { reads, diagnostic });
    }

    pub(super) fn followed_by(mut self, later: Self) -> Self {
        self.reports.extend(later.reports);
        self
    }

    pub(super) fn is_empty(&self) -> bool {
        self.reports.is_empty()
    }

    pub(super) fn unexplained(self, explains: impl Fn(&[Span]) -> bool) -> Diagnostics {
        let reports = self.reports.into_iter();
        reports
            .filter(|report| !explains(&report.reads))
            .map(|report| report.diagnostic)
            .collect()
    }
}
