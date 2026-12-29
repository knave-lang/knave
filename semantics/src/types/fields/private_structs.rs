use rustc_hash::FxHashMap;

use super::defining_module::DefiningModule;
use crate::core::{BindingId, CoreModule, FieldLabel, ModuleId, ModulePath};
use crate::modules::ModuleSources;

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
        self.hide_from(binding, &label.name, label.written_in.id())
    }

    pub(in crate::types) fn hide_from(
        &self,
        binding: BindingId,
        field: &str,
        reader: Option<ModuleId>,
    ) -> bool {
        (self.by_binding.get(&binding))
            .is_some_and(|module| !reader.is_some_and(|reader| module.shows(field, reader)))
    }

    pub(super) fn is_readable_outside_its_module(
        &self,
        binding: BindingId,
        modules: &[CoreModule],
    ) -> bool {
        let defining = self.by_binding.get(&binding).map(DefiningModule::id);
        defining.is_some_and(|defining| {
            (modules.iter())
                .any(|module| module.id != defining && !ModuleSources::is_prelude(&module.path))
        })
    }
}
