use rustc_hash::FxHashMap;

use crate::types::bounds::{DeclaredGenericBounds, UnifiedBounds};
use crate::types::traits::{CandidateAnswer, TraitTable};
use crate::types::ty::{Bound, Type, TypeVar};
use crate::types::unifier::{LiteralKind, Unifier};

pub(in crate::types) struct ReferentTraits<'a> {
    unifier: &'a Unifier,
    traits: &'a TraitTable,
    declared: DeclaredGenericBounds<'a>,
}

impl<'a> ReferentTraits<'a> {
    pub(in crate::types) fn new(
        unifier: &'a Unifier,
        traits: &'a TraitTable,
        declared: DeclaredGenericBounds<'a>,
    ) -> Self {
        Self {
            unifier,
            traits,
            declared,
        }
    }

    pub(in crate::types) fn has_every_bound_of(&self, variable: TypeVar, referent: &Type) -> bool {
        let referent_for_receiver = self.referent_for_receiver(variable, referent);
        self.unifier
            .substitution()
            .bounds(variable)
            .iter()
            .map(|bound| {
                self.unifier
                    .substitution()
                    .resolve_bound(bound)
                    .substituted_vars(&referent_for_receiver)
            })
            .all(|bound| self.traits.satisfies(&bound, referent, self))
    }

    fn referent_for_receiver(
        &self,
        variable: TypeVar,
        referent: &Type,
    ) -> FxHashMap<TypeVar, Type> {
        match self.unifier.substitution().shallow(&Type::Var(variable)) {
            Type::Var(last) => FxHashMap::from_iter([(last, self.literal_defaulted(referent))]),
            _ => FxHashMap::default(),
        }
    }

    fn literal_defaulted(&self, referent: &Type) -> Type {
        let literal = match referent {
            Type::Var(variable) => self.unifier.substitution().literal_kind(*variable),
            _ => None,
        };
        literal.map_or_else(|| referent.clone(), Self::default_type_of)
    }

    fn literal_has(&self, literal: LiteralKind, required: &Bound) -> bool {
        self.traits
            .satisfies(required, &Self::default_type_of(literal), self)
    }

    fn default_type_of(literal: LiteralKind) -> Type {
        literal.default_type()
    }

    fn unified_bounds(&self) -> UnifiedBounds<'a> {
        UnifiedBounds::new(self.declared, self.traits)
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
                .substitution()
                .literal_kind(*variable)
                .map(|literal| self.literal_has(literal, required)),
            _ => None,
        }
    }
}
