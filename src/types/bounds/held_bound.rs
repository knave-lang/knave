use super::bound_origin_problems::BoundOriginProblems;
use super::bound_origins::BoundOrigins;
use crate::diagnostic::{Diagnostic, Diagnostics};
use crate::source::Span;
use crate::types::failure_kind::FailureKind;
use crate::types::fields::FieldBoundProblems;
use crate::types::inferred_at::InferredAt;
use crate::types::missing_read::MissingRead;
use crate::types::settlement_verdicts::SettlementVerdicts;

pub(in crate::types) struct HeldBound {
    problems: FieldBoundProblems,
    open_read: String,
    origins: BoundOrigins,
}

impl HeldBound {
    pub(in crate::types) fn new(
        problems: FieldBoundProblems,
        open_read: String,
        origins: BoundOrigins,
    ) -> Self {
        Self {
            problems,
            open_read,
            origins,
        }
    }

    pub(in crate::types) fn after(
        &self,
        verdicts: &SettlementVerdicts,
        reported: &Diagnostics,
    ) -> Option<Diagnostic> {
        let reads = self.reads();
        if verdicts.refuses_any(&reads) {
            return None;
        }
        match verdicts.agreed_read(&reads) {
            Some(read) => Some(self.with(MissingRead::Known(read.clone()))),
            None => (!reported.has_errors() && !Self::waits(verdicts))
                .then(|| self.with(MissingRead::Open(self.open_read.clone()))),
        }
    }

    pub(in crate::types) fn awaits_any(&self, reads: &[Span]) -> bool {
        self.reads().iter().any(|read| reads.contains(read))
    }

    fn waits(verdicts: &SettlementVerdicts) -> bool {
        verdicts.failure_kind() == Some(FailureKind::Waiting)
    }

    fn reads(&self) -> Vec<Span> {
        InferredAt::of(&self.origins).spans().collect()
    }

    fn with(&self, read: MissingRead) -> Diagnostic {
        BoundOriginProblems::annotate(self.problems.missing(&read), &self.origins)
    }
}
