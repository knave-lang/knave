use std::rc::Rc;

use rustc_hash::FxHashMap;

use crate::core::{BindingId, CoreModule, FieldLabel, ModuleId, ModulePath, TypeExpr};

#[derive(Default)]
pub struct PrivateStructs {
    by_binding: FxHashMap<BindingId, DefiningModule>,
}

pub(in crate::types) struct DefiningModule {
    id: ModuleId,
    path: ModulePath,
    fields_of_macros: Vec<(Rc<str>, ModuleId)>,
}

impl PrivateStructs {
    pub(in crate::types) fn add(&mut self, binding: BindingId, module: DefiningModule) {
        self.by_binding.insert(binding, module);
    }

    pub(in crate::types) fn defining_module(&self, binding: BindingId) -> Option<&ModulePath> {
        self.by_binding.get(&binding).map(|module| &module.path)
    }

    pub(super) fn defining_ids(&self, structs: &[BindingId]) -> impl Iterator<Item = ModuleId> {
        (structs.iter())
            .filter_map(|binding| self.by_binding.get(binding))
            .map(|module| module.id)
    }

    pub(in crate::types) fn hide(&self, binding: BindingId, label: &FieldLabel) -> bool {
        (self.by_binding.get(&binding)).is_some_and(|module| !module.shows(label))
    }
}

impl DefiningModule {
    pub(in crate::types) fn new(module: &CoreModule, fields: &[(FieldLabel, TypeExpr)]) -> Self {
        let fields_of_macros = (fields.iter())
            .filter_map(|(label, _)| {
                let writer = label.written_in.id()?;
                (writer != module.id).then(|| (Rc::clone(&label.name), writer))
            })
            .collect();
        Self {
            id: module.id,
            path: module.path.clone(),
            fields_of_macros,
        }
    }

    fn shows(&self, label: &FieldLabel) -> bool {
        (label.written_in.id()).is_some_and(|reader| {
            reader == self.id || self.is_written_by_macro_of(reader, &label.name)
        })
    }

    fn is_written_by_macro_of(&self, reader: ModuleId, field: &str) -> bool {
        (self.fields_of_macros.iter()).any(|(name, writer)| **name == *field && *writer == reader)
    }
}
