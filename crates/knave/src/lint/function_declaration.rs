use super::declared_signature::DeclaredSignature;
use super::trial_candidate::TrialCandidate;
use crate::core::{BindingId, ModulePath};
use crate::source::Span;

#[derive(Clone)]
pub struct FunctionDeclaration {
    pub function: BindingId,
    pub module: ModulePath,
    pub span: Span,
    pub signature: DeclaredSignature,
    pub parameters: Vec<BindingId>,
}

impl TrialCandidate for FunctionDeclaration {
    fn binding(&self) -> BindingId {
        self.function
    }

    fn module(&self) -> &ModulePath {
        &self.module
    }

    fn span(&self) -> Span {
        self.span
    }

    fn needs_a_trial(&self) -> bool {
        !self.signature.writes_lifetime()
    }
}
