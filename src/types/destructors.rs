use rustc_hash::FxHashSet;

use super::declarations::TraitDeclarations;
use super::ty::Type;
use super::typed_trait_impl::TypedTraitImpl;
use crate::core::BindingId;

pub struct Destructors<'a> {
    traits: &'a TraitDeclarations,
}

impl<'a> Destructors<'a> {
    pub fn new(traits: &'a TraitDeclarations) -> Self {
        Self { traits }
    }

    pub fn implementations(&self) -> impl Iterator<Item = &'a TypedTraitImpl> {
        let paths = self.traits.rust_paths();
        (self.traits.impls().iter())
            .filter(move |implementation| paths.is_destructor(implementation.trait_binding))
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
