use super::capture_report::CaptureReport;
use super::given_kinds::GivenKinds;
use crate::core::BindingId;
use crate::types::{Copying, TypedLambda};

pub(in crate::ownership) struct ClosureReport {
    captures: CaptureReport,
    taken_captures: Copying,
}

impl ClosureReport {
    pub(in crate::ownership) fn new(captures: CaptureReport, taken_captures: Copying) -> Self {
        Self {
            captures,
            taken_captures,
        }
    }

    pub(in crate::ownership) fn captures(&self) -> &CaptureReport {
        &self.captures
    }

    pub(super) fn kinds(&self) -> GivenKinds {
        self.captures.kinds().taking(self.taken_captures)
    }

    pub(super) fn capture(&self) -> Option<BindingId> {
        self.captures.capture()
    }

    pub(super) fn write_to(&self, lambda: &mut TypedLambda) {
        self.captures.write_to(lambda);
        lambda.facts.taken_captures = self.taken_captures;
    }
}
