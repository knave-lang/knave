use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::types::declarations::TraitDeclarations;
use crate::types::ty::Type;
use crate::types::typed::TypedTraitImpl;

pub struct Destructors<'a> {
    traits: &'a TraitDeclarations,
}

impl<'a> Destructors<'a> {
    pub fn new(traits: &'a TraitDeclarations) -> Self {
        Self { traits }
    }

    pub fn implementations(&self) -> impl Iterator<Item = &'a TypedTraitImpl> {
        let implemented = self.implemented_traits();
        let candidates = if implemented.is_empty() {
            &[]
        } else {
            self.traits.impls()
        };
        (candidates.iter())
            .filter(move |implementation| implemented.contains(&implementation.trait_binding))
    }

    pub fn implemented_traits(&self) -> Vec<BindingId> {
        (self.traits.rust_paths().destructors().iter().copied())
            .filter(|binding| self.has_rows(*binding))
            .collect()
    }

    fn has_rows(&self, binding: BindingId) -> bool {
        (self.traits.table().get(binding)).is_some_and(|dropping| dropping.rows().get().is_some())
    }

    pub fn types(&self) -> FxHashSet<BindingId> {
        self.implementations()
            .filter_map(|destructor| match &destructor.implementor {
                Type::Named(head, _) => Some(*head),
                _ => None,
            })
            .collect()
    }
}
