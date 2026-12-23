use rustc_hash::FxHashMap;

use super::declarations::Declarations;
use super::path_trait_rules::PathTraitRules;
use super::ty::{GenericId, GenericParam, Type};
use crate::core::CloneTrait;

pub struct CloneRules<'a> {
    clone: PathTraitRules<'a>,
}

impl<'a> CloneRules<'a> {
    pub fn new(
        declarations: &'a Declarations,
        generics: &'a FxHashMap<GenericId, GenericParam>,
    ) -> Self {
        Self {
            clone: PathTraitRules::new(declarations, generics, CloneTrait::PATH),
        }
    }

    pub fn is_clone(&self, value: &Type) -> bool {
        self.clone.hold_for(value)
    }
}
