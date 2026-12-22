use rustc_hash::FxHashMap;

use super::failure_kind::FailureKind;
use super::pasted_type::PastedType;
use super::settlement_failure::SettlementFailure;
use crate::diagnostic::{Diagnostic, Diagnostics};
use crate::source::Span;

#[derive(Default)]
pub(super) struct SettlementVerdicts {
    refused: Vec<(Vec<Span>, Diagnostic)>,
    waiting: Diagnostics,
    agreed: FxHashMap<Span, PastedType>,
}

impl SettlementVerdicts {
    pub(super) fn refuse(&mut self, reads: impl Iterator<Item = Span>, refusal: Diagnostic) {
        self.refused.push((reads.collect(), refusal));
    }

    pub(super) fn wait(&mut self, refusal: Diagnostic) {
        self.waiting.push(refusal);
    }

    pub(super) fn agree(&mut self, read: Span, shown: PastedType) {
        self.agreed.insert(read, shown);
    }

    pub(super) fn refuses_any(&self, reads: &[Span]) -> bool {
        (self.refused.iter()).any(|(refused, _)| refused.iter().any(|read| reads.contains(read)))
    }

    pub(super) fn agreed_read(&self, reads: &[Span]) -> Option<&PastedType> {
        (reads.iter()).find_map(|read| self.agreed.get(read))
    }

    pub(super) fn failure_kind(&self) -> Option<FailureKind> {
        if !self.refused.is_empty() {
            Some(FailureKind::Refused)
        } else {
            (!self.waiting.is_empty()).then_some(FailureKind::Waiting)
        }
    }

    pub(super) fn into_failure(self) -> Option<SettlementFailure> {
        match self.failure_kind()? {
            FailureKind::Refused => {
                let refusals = self.refused.into_iter().map(|(_, refusal)| refusal);
                let refusals = Diagnostics::from_iter(refusals).distinct();
                Some(SettlementFailure::Refused(refusals))
            }
            FailureKind::Waiting => Some(SettlementFailure::Waiting(self.waiting)),
        }
    }
}
