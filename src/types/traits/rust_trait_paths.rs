use std::rc::Rc;

use knave_expand::rust_trait_path::RustTraitPath;
use rustc_hash::FxHashMap;

use crate::core::{BindingId, DropTrait, RustTraitDeclaration};
use crate::types::fields::FieldTraits;

#[derive(Default)]
pub struct RustTraitPaths {
    recorded: FxHashMap<BindingId, RecordedPath>,
    pub(in crate::types) field_traits: FieldTraits,
}

pub(in crate::types) struct RecordedPath {
    pub(in crate::types) written: Rc<str>,
    pub(in crate::types) resolved: RustTraitPath,
}

impl RecordedPath {
    fn is_destructor(&self) -> bool {
        self.resolved.is(DropTrait::PATH)
    }
}

impl RustTraitPaths {
    pub fn field_traits(&self) -> &FieldTraits {
        &self.field_traits
    }

    pub fn written(&self, binding: BindingId) -> Option<&Rc<str>> {
        Some(&self.recorded.get(&binding)?.written)
    }

    pub fn is_destructor(&self, binding: BindingId) -> bool {
        self.recorded
            .get(&binding)
            .is_some_and(RecordedPath::is_destructor)
    }

    pub fn destructors(&self) -> impl Iterator<Item = BindingId> {
        self.recorded
            .iter()
            .filter(|(_, path)| path.is_destructor())
            .map(|(binding, _)| *binding)
    }

    pub(in crate::types) fn recorded(&self, binding: BindingId) -> Option<&RecordedPath> {
        self.recorded.get(&binding)
    }

    pub(in crate::types) fn record(&mut self, declaration: &RustTraitDeclaration) {
        let recorded = RecordedPath {
            written: Rc::clone(&declaration.path),
            resolved: declaration.resolved_path.clone(),
        };
        self.recorded.insert(declaration.binding, recorded);
    }
}
