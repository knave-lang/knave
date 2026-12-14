use crate::core::{BindingArena, BindingId, BindingKind, ModuleId, Namespace};
use crate::modules::ModuleRegistry;
use crate::reader::Symbol;
use crate::scope::{BindingTable, Phase, Resolution};

pub(super) struct TopLevelLookup<'t> {
    table: &'t BindingTable,
    modules: &'t ModuleRegistry,
    bindings: &'t BindingArena,
}

impl<'t> TopLevelLookup<'t> {
    pub(super) fn new(
        table: &'t BindingTable,
        modules: &'t ModuleRegistry,
        bindings: &'t BindingArena,
    ) -> Self {
        Self {
            table,
            modules,
            bindings,
        }
    }

    pub(super) fn global(&self, module: ModuleId, name: &str) -> Option<BindingId> {
        let symbol = Symbol::with_scopes(name, self.modules.get(module).scopes().set());
        let names = self.table.visible_names();
        let candidates = names.largest_candidates(&symbol, Namespace::Value, Phase::Runtime);
        match candidates.resolution() {
            Resolution::Bound(binding) if self.is_global(binding) => Some(binding),
            _ => None,
        }
    }

    pub(super) fn name(&self, binding: BindingId) -> &'t str {
        self.bindings.get(binding).name()
    }

    fn is_global(&self, binding: BindingId) -> bool {
        matches!(self.bindings.get(binding).kind(), BindingKind::Global(_))
    }
}
