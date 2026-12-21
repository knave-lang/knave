use crate::types::traits::{CandidateAnswer, TraitTable};
use crate::types::ty::{Bound, GenericId, Type};
use crate::types::unifier::{LiteralKind, Unifier};

pub(in crate::types) struct ReferentTraits<'a> {
    unifier: &'a Unifier,
    traits: &'a TraitTable,
}

impl<'a> ReferentTraits<'a> {
    pub(in crate::types) fn new(unifier: &'a Unifier, traits: &'a TraitTable) -> Self {
        Self { unifier, traits }
    }

    pub(in crate::types) fn has_every_bound(&self, bounds: &[Bound], referent: &Type) -> bool {
        bounds
            .iter()
            .all(|bound| self.traits.satisfies(bound, referent, self))
    }

    pub(in crate::types) fn is_open(&self, referent: &Type) -> bool {
        self.is_unknown(referent) || referent.parts().into_iter().any(|part| self.is_open(part))
    }

    pub(in crate::types) fn is_unknown(&self, referent: &Type) -> bool {
        matches!(referent, Type::Var(variable) if self.unifier.literal_kind(*variable).is_none())
    }

    fn generic_has(&self, generic: GenericId, required: &Bound) -> bool {
        self.unifier
            .generic_bounds(generic)
            .iter()
            .any(|declared| self.traits.implies(declared, required, generic))
    }

    fn literal_has(&self, literal: LiteralKind, required: &Bound) -> bool {
        let defaulted = Type::Primitive(literal.default_type());
        self.traits.satisfies(required, &defaulted, self)
    }
}

impl CandidateAnswer for ReferentTraits<'_> {
    fn answer(&self, candidate: &Type, required: &Bound) -> Option<bool> {
        match candidate {
            Type::Generic(generic) => Some(self.generic_has(*generic, required)),
            Type::Var(variable) => self
                .unifier
                .literal_kind(*variable)
                .map(|literal| self.literal_has(literal, required)),
            _ => None,
        }
    }
}
