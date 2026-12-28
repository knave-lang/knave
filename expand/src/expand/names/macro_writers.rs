use crate::core::{BindingId, BindingKind, ModuleId};
use crate::expand::ExpansionTables;
use crate::expand::field_keyword::FieldLabels;
use crate::reader::Symbol;

pub(super) struct MacroWriters<'t> {
    tables: &'t ExpansionTables,
    labels: FieldLabels<'t>,
}

impl<'t> MacroWriters<'t> {
    pub(super) fn new(tables: &'t ExpansionTables, labels: FieldLabels<'t>) -> Self {
        Self { tables, labels }
    }

    pub(super) fn of_use(&self, symbol: &Symbol, used: BindingId) -> Vec<ModuleId> {
        if !matches!(self.kind(used), BindingKind::Global(_)) {
            return Vec::new();
        }
        let macros = self.macro_modules(symbol);
        let writer = (!macros.is_empty()).then(|| self.labels.writing_module(symbol));
        macros.into_iter().chain(writer.flatten()).collect()
    }

    fn macro_modules(&self, symbol: &Symbol) -> Vec<ModuleId> {
        let introductions = self.tables.scopes.introductions();
        let Some(latest) = introductions.on(symbol).max() else {
            return Vec::new();
        };
        let macros = &self.tables.macro_origins.introducing_macros;
        (macros.written_macros_behind(latest))
            .filter_map(|called| self.kind(called).defining_module())
            .collect()
    }

    fn kind(&self, binding: BindingId) -> BindingKind {
        self.tables.bindings.get(binding).kind()
    }
}
