use rustc_hash::FxHashMap;

use super::key_match::KeyMatch;
use super::key_match_trial::KeyMatchTrial;
use super::{LiteralKinds, UnificationTrials};
use crate::types::ty::{Type, TypeVar};

pub(super) struct QueryLiterals<'c, C> {
    trial: KeyMatchTrial<'c, C>,
    types: FxHashMap<TypeVar, Type>,
}

impl<'c, C: LiteralKinds + UnificationTrials> QueryLiterals<'c, C> {
    pub(super) fn of_refused(candidates: &[KeyMatch], trial: KeyMatchTrial<'c, C>) -> Self {
        let mut literals = Self {
            trial,
            types: FxHashMap::default(),
        };
        for candidate in candidates {
            literals.take_types_of(candidate);
        }
        literals
    }

    pub(super) fn typed(&self, query: &Type) -> Type {
        query.substitute_vars(&self.types)
    }

    fn take_types_of(&mut self, candidate: &KeyMatch) {
        match candidate.query {
            Type::Var(literal) if self.trial.accepts(candidate) => {
                (self.types.entry(literal)).or_insert_with(|| candidate.key.clone());
            }
            _ => (candidate.parts().iter()).for_each(|part| self.take_types_of(part)),
        }
    }
}
