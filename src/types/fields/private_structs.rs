use rustc_hash::FxHashMap;

use super::defining_module::DefiningModule;
use crate::core::{BindingId, FieldLabel, ModuleId, ModulePath};

#[derive(Default)]
pub struct PrivateStructs {
    by_binding: FxHashMap<BindingId, DefiningModule>,
}

impl PrivateStructs {
    pub(in crate::types) fn add(&mut self, binding: BindingId, module: DefiningModule) {
        self.by_binding.insert(binding, module);
    }

    pub(in crate::types) fn defining_module(&self, binding: BindingId) -> Option<&ModulePath> {
        self.by_binding.get(&binding).map(DefiningModule::path)
    }

    pub(super) fn defining_ids(&self, structs: &[BindingId]) -> impl Iterator<Item = ModuleId> {
        (structs.iter())
            .filter_map(|binding| self.by_binding.get(binding))
            .map(DefiningModule::id)
    }

    pub(in crate::types) fn hide(&self, binding: BindingId, label: &FieldLabel) -> bool {
        (self.by_binding.get(&binding)).is_some_and(|module| !module.shows(label))
    }
}
