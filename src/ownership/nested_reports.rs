use rustc_hash::FxHashMap;

use super::capture_report::CaptureReport;
use super::lambda_address::LambdaAddress;
use crate::core::BindingId;
use crate::types::{ClosureKind, TypedLambda};

#[derive(Default)]
pub struct NestedReports {
    reports: FxHashMap<LambdaAddress, CaptureReport>,
}

impl NestedReports {
    pub fn record(&mut self, lambda: &TypedLambda, report: CaptureReport) {
        self.reports.insert(LambdaAddress::of(lambda), report);
    }

    pub fn take(&mut self, lambda: &TypedLambda) -> Option<CaptureReport> {
        self.reports.remove(&LambdaAddress::of(lambda))
    }

    #[cfg(test)]
    pub fn knows(&self, lambda: &TypedLambda) -> bool {
        self.reports.contains_key(&LambdaAddress::of(lambda))
    }

    pub fn forget(&mut self) {
        self.reports.clear();
    }

    pub fn kind(&self, lambda: &TypedLambda) -> ClosureKind {
        self.reports
            .get(&LambdaAddress::of(lambda))
            .map_or(lambda.kind, CaptureReport::kind)
    }

    pub fn capture(&self, lambda: &TypedLambda) -> Option<BindingId> {
        match self.reports.get(&LambdaAddress::of(lambda)) {
            Some(report) => report.capture(),
            None => CaptureReport::capture_of(
                lambda.kind,
                lambda.facts.changed_capture,
                lambda.facts.first_moved_capture(),
            ),
        }
    }
}
