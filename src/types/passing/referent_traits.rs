use crate::types::bounds::UnifiedBounds;
use crate::types::traits::{CandidateAnswer, TraitTable};
use crate::types::ty::{Bound, Type, TypeVar};
use crate::types::unifier::{LiteralKind, Unifier};

pub(in crate::types) struct ReferentTraits<'a> {
    unifier: &'a Unifier,
    traits: &'a TraitTable,
}

impl<'a> ReferentTraits<'a> {
    pub(in crate::types) fn new(unifier: &'a Unifier, traits: &'a TraitTable) -> Self {
        Self { unifier, traits }
    }

    pub(in crate::types) fn has_every_bound_of(&self, variable: TypeVar, referent: &Type) -> bool {
        self.unifier
            .bounds(variable)
            .iter()
            .map(|bound| self.unified_bounds().resolved(bound))
            .all(|bound| self.is_decided(&bound) && self.traits.satisfies(&bound, referent, self))
    }

    fn is_decided(&self, bound: &Bound) -> bool {
        bound
            .argument
            .as_ref()
            .is_none_or(|argument| !argument.has_vars())
    }

    fn literal_has(&self, literal: LiteralKind, required: &Bound) -> bool {
        let defaulted = Type::Primitive(literal.default_type());
        self.traits.satisfies(required, &defaulted, self)
    }

    fn unified_bounds(&self) -> UnifiedBounds<'a> {
        UnifiedBounds::new(self.unifier, self.traits)
    }
}

impl CandidateAnswer for ReferentTraits<'_> {
    fn answer(&self, candidate: &Type, required: &Bound) -> Option<bool> {
        match candidate {
            Type::Generic(generic) => Some(
                self.unified_bounds()
                    .declared_bound_implies(*generic, required),
            ),
            Type::Var(variable) => self
                .unifier
                .literal_kind(*variable)
                .map(|literal| self.literal_has(literal, required)),
            _ => None,
        }
    }
}
