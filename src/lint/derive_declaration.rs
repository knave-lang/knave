use super::trial_candidate::TrialCandidate;
use crate::core::{BindingId, ModulePath};
use crate::source::Span;

pub struct DeriveDeclaration {
    pub target: BindingId,
    pub module: ModulePath,
    pub span: Span,
    pub listed: Vec<BindingId>,
    pub needs_trial: bool,
}

impl TrialCandidate for DeriveDeclaration {
    fn binding(&self) -> BindingId {
        self.target
    }

    fn module(&self) -> &ModulePath {
        &self.module
    }

    fn span(&self) -> Span {
        self.span
    }

    fn needs_a_trial(&self) -> bool {
        self.needs_trial
    }
}
