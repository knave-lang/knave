use crate::types::traits::{CandidateAnswer, GenericAnswer};
use crate::types::ty::{Bound, Type};
use crate::types::unification::Unifier;

pub(in crate::types) struct DeclaredGenericBounds<'u> {
    unifier: &'u Unifier,
}

impl<'u> DeclaredGenericBounds<'u> {
    pub(in crate::types) fn new(unifier: &'u Unifier) -> Self {
        Self { unifier }
    }
}

impl CandidateAnswer for DeclaredGenericBounds<'_> {
    fn answer(&self, candidate: &Type, required: &Bound) -> Option<bool> {
        let declares =
            |generic, bound: &Bound| self.unifier.generic_bounds(generic).contains(bound);
        GenericAnswer::new(declares).answer(candidate, required)
    }
}
