use rustc_hash::FxHashMap;

use super::failure_kind::FailureKind;
use super::settlement_failure::SettlementFailure;
use crate::diagnostic::{Diagnostic, Diagnostics};
use crate::source::Span;
use crate::types::pasted_type::SuggestedType;

#[derive(Default)]
pub(in crate::types) struct SettlementVerdicts {
    refused: Vec<(Vec<Span>, Diagnostic)>,
    waiting: Diagnostics,
    agreed: FxHashMap<Span, SuggestedType>,
}

impl SettlementVerdicts {
    pub(in crate::types) fn refuse(
        &mut self,
        reads: impl Iterator<Item = Span>,
        refusal: Diagnostic,
    ) {
        self.refused.push((reads.collect(), refusal));
    }

    pub(in crate::types) fn wait(&mut self, refusal: Diagnostic) {
        self.waiting.push(refusal);
    }

    pub(in crate::types) fn agree(&mut self, read: Span, agreed: SuggestedType) {
        self.agreed.insert(read, agreed);
    }

    pub(in crate::types) fn refuses_any(&self, reads: &[Span]) -> bool {
        (self.refused.iter()).any(|(refused, _)| refused.iter().any(|read| reads.contains(read)))
    }

    pub(in crate::types) fn agreed_read(&self, reads: &[Span]) -> Option<&SuggestedType> {
        (reads.iter()).find_map(|read| self.agreed.get(read))
    }

    pub(in crate::types) fn failure_kind(&self) -> Option<FailureKind> {
        if !self.refused.is_empty() {
            Some(FailureKind::Refused)
        } else {
            (!self.waiting.is_empty()).then_some(FailureKind::Waiting)
        }
    }

    pub(in crate::types) fn into_failure(self) -> Option<SettlementFailure> {
        match self.failure_kind()? {
            FailureKind::Refused => {
                let refusals = self.refused.into_iter().map(|(_, refusal)| refusal);
                Some(SettlementFailure::Refused(
                    Diagnostics::from_iter(refusals).distinct(),
                ))
            }
            FailureKind::Waiting => Some(SettlementFailure::Waiting(self.waiting)),
        }
    }
}
