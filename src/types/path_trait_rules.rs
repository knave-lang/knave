use rustc_hash::FxHashMap;

use super::declarations::Declarations;
use super::possible_instances::PossibleInstances;
use super::traits::TraitTable;
use super::ty::{Bound, GenericId, GenericParam, Type};
use crate::core::BindingId;
use crate::types::{CandidateAnswer, GenericAnswer};

pub struct PathTraitRules<'a> {
    traits: &'a TraitTable,
    generics: &'a FxHashMap<GenericId, GenericParam>,
    path_traits: Vec<BindingId>,
}

impl<'a> PathTraitRules<'a> {
    pub fn new(
        declarations: &'a Declarations,
        generics: &'a FxHashMap<GenericId, GenericParam>,
        path: &str,
    ) -> Self {
        let traits = declarations.traits().table();
        Self {
            traits,
            generics,
            path_traits: traits.with_paths(&[path]),
        }
    }

    pub fn first_trait(&self) -> Option<BindingId> {
        self.path_traits.first().copied()
    }

    pub fn hold_for(&self, value: &Type) -> bool {
        self.hold_when(value, |_| None)
    }

    pub fn hold_when(&self, value: &Type, known: impl Fn(&Type) -> Option<bool>) -> bool {
        let generics = GenericAnswer::new(|generic, _| self.hold_for_generic(generic));
        let answer = |candidate: &Type, required: &Bound| {
            known(candidate).or_else(|| generics.answer(candidate, required))
        };
        (self.path_traits.iter())
            .any(|required| (self.traits).satisfies(&Bound::plain(*required), value, &answer))
    }

    pub fn hold_for_some_instance_when(
        &self,
        value: &Type,
        known: impl Fn(&Type) -> Option<bool>,
    ) -> bool {
        PossibleInstances::new(self.traits, &self.path_traits, known).any_satisfies(value)
    }

    fn hold_for_generic(&self, generic: GenericId) -> bool {
        self.generics.get(&generic).is_some_and(|param| {
            param.bounds.iter().any(|bound| {
                self.traits.brings(bound, &|brought| {
                    self.path_traits.contains(&brought.binding)
                })
            })
        })
    }
}
