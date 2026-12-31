use rustc_hash::FxHashMap;

use crate::types::traits::{CandidateAnswer, GenericAnswer};
use crate::types::ty::{Bound, GenericId, GenericParam, Type};

#[derive(Clone, Copy)]
pub(in crate::types) struct DeclaredGenericBounds<'g> {
    generics: &'g FxHashMap<GenericId, GenericParam>,
}

impl<'g> DeclaredGenericBounds<'g> {
    pub(in crate::types) fn new(generics: &'g FxHashMap<GenericId, GenericParam>) -> Self {
        Self { generics }
    }

    pub(in crate::types) fn of(self, generic: GenericId) -> &'g [Bound] {
        (self.generics.get(&generic))
            .map(|param| param.bounds.as_slice())
            .unwrap_or_default()
    }
}

impl CandidateAnswer for DeclaredGenericBounds<'_> {
    fn answer(&self, candidate: &Type, required: &Bound) -> Option<bool> {
        let declares = |generic, bound: &Bound| self.of(generic).contains(bound);
        GenericAnswer::new(declares).answer(candidate, required)
    }
}
