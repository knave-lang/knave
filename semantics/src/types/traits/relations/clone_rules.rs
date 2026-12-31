use rustc_hash::FxHashMap;

use super::path_trait_rules::PathTraitRules;
use crate::core::CloneTrait;
use crate::types::declarations::Declarations;
use crate::types::ty::{GenericId, GenericParam, Type};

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
