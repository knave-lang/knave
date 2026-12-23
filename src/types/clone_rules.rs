use rustc_hash::FxHashMap;

use super::declarations::Declarations;
use super::traits::TraitTable;
use super::ty::{Bound, GenericId, GenericParam, Type};
use crate::core::{BindingId, CloneTrait};
use crate::types::GenericAnswer;

pub struct CloneRules<'a> {
    traits: &'a TraitTable,
    generics: &'a FxHashMap<GenericId, GenericParam>,
    clone_traits: Vec<BindingId>,
}

impl<'a> CloneRules<'a> {
    pub fn new(
        declarations: &'a Declarations,
        generics: &'a FxHashMap<GenericId, GenericParam>,
    ) -> Self {
        let traits = declarations.traits().table();
        Self {
            traits,
            generics,
            clone_traits: traits.with_paths(&[CloneTrait::PATH]),
        }
    }

    pub fn is_clone(&self, value: &Type) -> bool {
        self.clone_traits.iter().any(|clone| {
            self.traits.satisfies(
                &Bound::plain(*clone),
                value,
                &GenericAnswer::new(|generic, _| self.generic_is_clone(generic)),
            )
        })
    }

    fn generic_is_clone(&self, generic: GenericId) -> bool {
        self.generics.get(&generic).is_some_and(|param| {
            param.bounds.iter().any(|bound| {
                self.traits.brings(bound, &|brought| {
                    self.clone_traits.contains(&brought.binding)
                })
            })
        })
    }
}
