use knave_expand::rust_trait_path::RustTraitPath;
use rustc_hash::FxHashSet;

use crate::core::{BindingId, Item, ItemKind};
use crate::expand::Program;

pub struct ImplementedRustTraits<'p> {
    paths: Vec<&'p RustTraitPath>,
}

impl<'p> ImplementedRustTraits<'p> {
    pub fn of(program: &'p Program) -> Self {
        let implemented: FxHashSet<BindingId> = Self::items(program)
            .filter_map(Self::implemented_trait)
            .collect();
        let paths = Self::items(program)
            .filter_map(|item| match &item.kind {
                ItemKind::RustTrait(declared) if implemented.contains(&declared.binding) => {
                    Some(&declared.resolved_path)
                }
                _ => None,
            })
            .collect();
        Self { paths }
    }

    pub fn contain(&self, full_path: &str) -> bool {
        self.paths
            .iter()
            .any(|path| path.is_with_any_arguments(full_path))
    }

    fn items(program: &'p Program) -> impl Iterator<Item = &'p Item> {
        program.modules.iter().flat_map(|module| &module.items)
    }

    fn implemented_trait(item: &Item) -> Option<BindingId> {
        match &item.kind {
            ItemKind::Impl(implemented, ..) => Some(*implemented),
            _ => None,
        }
    }
}
