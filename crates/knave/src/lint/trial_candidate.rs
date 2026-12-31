use crate::core::{BindingId, ModulePath};
use crate::source::Span;

pub trait TrialCandidate {
    fn binding(&self) -> BindingId;

    fn module(&self) -> &ModulePath;

    fn span(&self) -> Span;

    fn needs_a_trial(&self) -> bool;
}
