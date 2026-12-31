use rustc_hash::FxHashMap;

use super::disputed_literals::DisputedLiterals;
use crate::core::{BindingId, FloatingTrait, NumberTrait};
use crate::types::traits::TraitTable;
use crate::types::ty::{Bound, Type, TypeVar};
use crate::types::unifier::{LiteralKind, Unifier};

pub(in crate::types) struct DisputedVariables<'a> {
    disputed: &'a DisputedLiterals,
    unifier: &'a Unifier,
    traits: &'a TraitTable,
}

impl<'a> DisputedVariables<'a> {
    pub(in crate::types) fn new(
        disputed: &'a DisputedLiterals,
        unifier: &'a Unifier,
        traits: &'a TraitTable,
    ) -> Self {
        Self {
            disputed,
            unifier,
            traits,
        }
    }

    pub(in crate::types) fn bounds_in<'t>(
        &self,
        members: impl Iterator<Item = (BindingId, &'t Type)>,
    ) -> FxHashMap<TypeVar, Bound> {
        members
            .flat_map(|(member, inferred)| {
                (self.disputed).variables_of(member, &self.unifier.resolve(inferred))
            })
            .filter_map(|var| Some((var, self.number_bound(var)?)))
            .collect()
    }

    fn number_bound(&self, var: TypeVar) -> Option<Bound> {
        let path = match self.unifier.literal_kind(var)? {
            LiteralKind::Integer => NumberTrait::PATH,
            LiteralKind::Float => FloatingTrait::PATH,
            LiteralKind::Text | LiteralKind::Boolean => return None,
        };
        let declared = self.traits.with_paths(&[path]);
        declared.first().copied().map(Bound::plain)
    }
}
