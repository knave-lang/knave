use super::failure_kind::FailureKind;
use super::settlement_failure::SettlementFailure;
use super::settlement_verdicts::SettlementVerdicts;
use crate::diagnostic::Diagnostics;
use crate::source::Span;
use crate::types::open_round_end::OpenRoundEnd;

pub(in crate::types) struct RoundFailure {
    reported: Diagnostics,
    open: OpenRoundEnd,
    trailing: Diagnostics,
}

impl RoundFailure {
    pub(in crate::types) fn new(
        reported: Diagnostics,
        open: OpenRoundEnd,
        trailing: Diagnostics,
    ) -> Self {
        Self {
            reported,
            open,
            trailing,
        }
    }

    pub(in crate::types) fn fails(reported: &Diagnostics, open: &OpenRoundEnd) -> bool {
        reported.has_errors() || !open.missing.is_empty() || !open.held.is_empty()
    }

    pub(in crate::types) fn alone(self) -> Diagnostics {
        self.ended(SettlementVerdicts::default())
    }

    pub(in crate::types) fn ended(mut self, verdicts: SettlementVerdicts) -> Diagnostics {
        let bounds = self.shown_bounds(&verdicts);
        let missing = self.take_shown_missing(&verdicts);
        let Self {
            mut reported,
            trailing,
            ..
        } = self;
        let explained = reported.has_errors() || !missing.is_empty();
        reported.extend(missing);
        match verdicts.into_failure() {
            Some(SettlementFailure::Refused(refusals)) => reported.extend(refusals),
            Some(SettlementFailure::Waiting(waiting)) if !explained => reported.extend(waiting),
            Some(SettlementFailure::Waiting(_)) | None => {}
        }
        reported.extend(bounds);
        reported.extend(trailing);
        reported
    }

    fn shown_bounds(&self, verdicts: &SettlementVerdicts) -> Diagnostics {
        let shown = (self.open.held.iter()).filter_map(|held| held.after(verdicts, &self.reported));
        Diagnostics::from_iter(shown).distinct()
    }

    fn take_shown_missing(&mut self, verdicts: &SettlementVerdicts) -> Diagnostics {
        let missing = std::mem::take(&mut self.open.missing);
        missing.unexplained(|reads| self.is_explained_by_a_read(reads, verdicts))
    }

    fn is_explained_by_a_read(&self, reads: &[Span], verdicts: &SettlementVerdicts) -> bool {
        let awaited = self.open.held.iter().any(|held| held.awaits_any(reads));
        let refused = verdicts.failure_kind() == Some(FailureKind::Refused);
        awaited || (refused && !reads.is_empty())
    }
}
