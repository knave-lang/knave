use rustc_hash::FxHashMap;

use super::key_match::KeyMatch;
use super::key_match_trial::KeyMatchTrial;
use crate::types::forms::{LiteralKinds, UnificationTrials};
use crate::types::ty::{Type, TypeVar};

pub(in crate::types::forms) struct OpenQueryTypes<'c, C> {
    trial: KeyMatchTrial<'c, C>,
    types: FxHashMap<TypeVar, Type>,
}

impl<'c, C: LiteralKinds + UnificationTrials> OpenQueryTypes<'c, C> {
    pub(in crate::types::forms) fn of_refused(
        candidates: &[KeyMatch],
        trial: KeyMatchTrial<'c, C>,
    ) -> Self {
        let mut open_types = Self {
            trial,
            types: FxHashMap::default(),
        };
        for candidate in candidates {
            open_types.take_types_of(candidate);
        }
        open_types
    }

    pub(in crate::types::forms) fn typed(&self, query: &Type) -> Type {
        query.substitute_vars(&self.types)
    }

    fn take_types_of(&mut self, candidate: &KeyMatch) {
        match candidate.query {
            Type::Var(open) if self.trial.accepts(candidate) => {
                (self.types.entry(open)).or_insert_with(|| candidate.key.clone());
            }
            _ => (candidate.parts().iter()).for_each(|part| self.take_types_of(part)),
        }
    }
}
