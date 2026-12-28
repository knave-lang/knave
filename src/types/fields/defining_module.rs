use std::rc::Rc;

use crate::core::{CoreModule, FieldLabel, ModuleId, ModulePath, TypeExpr};

pub(in crate::types) struct DefiningModule {
    id: ModuleId,
    path: ModulePath,
    fields_of_macros: Vec<(Rc<str>, ModuleId)>,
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

    pub(super) fn id(&self) -> ModuleId {
        self.id
    }

    pub(super) fn path(&self) -> &ModulePath {
        &self.path
    }

    pub(super) fn shows(&self, label: &FieldLabel) -> bool {
        (label.written_in.id()).is_some_and(|reader| {
            reader == self.id || self.is_written_by_macro_of(reader, &label.name)
        })
    }

    fn is_written_by_macro_of(&self, reader: ModuleId, field: &str) -> bool {
        (self.fields_of_macros.iter()).any(|(name, writer)| **name == *field && *writer == reader)
    }
}
