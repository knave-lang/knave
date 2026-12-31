use std::rc::Rc;

use knave_expand::rust_trait_path::RustTraitPath;
use rustc_hash::FxHashMap;

use crate::core::{BindingId, DropTrait, RustTraitDeclaration};
use crate::types::fields::FieldTraits;

#[derive(Default)]
pub struct RustTraitPaths {
    recorded: FxHashMap<BindingId, RecordedPath>,
    destructors: Vec<BindingId>,
    pub(in crate::types) field_traits: FieldTraits,
}

pub(in crate::types) struct RecordedPath {
    pub(in crate::types) written: Rc<str>,
    pub(in crate::types) resolved: RustTraitPath,
}

impl RustTraitPaths {
    pub fn field_traits(&self) -> &FieldTraits {
        &self.field_traits
    }

    pub fn written(&self, binding: BindingId) -> Option<&Rc<str>> {
        Some(&self.recorded.get(&binding)?.written)
    }

    pub fn all_written(&self) -> impl Iterator<Item = &Rc<str>> {
        self.recorded.values().map(|recorded| &recorded.written)
    }

    pub fn is_destructor(&self, binding: BindingId) -> bool {
        self.destructors.contains(&binding)
    }

    pub fn destructors(&self) -> &[BindingId] {
        &self.destructors
    }

    pub(in crate::types) fn recorded(&self, binding: BindingId) -> Option<&RecordedPath> {
        self.recorded.get(&binding)
    }

    pub(in crate::types) fn record(&mut self, declaration: &RustTraitDeclaration) {
        let recorded = RecordedPath {
            written: Rc::clone(&declaration.path),
            resolved: declaration.resolved_path.clone(),
        };
        if recorded.resolved.is(DropTrait::PATH) {
            self.destructors.push(declaration.binding);
        }
        self.recorded.insert(declaration.binding, recorded);
    }
}
