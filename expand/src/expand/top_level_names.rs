use crate::core::{BindingId, ModuleId, Namespace};
use crate::modules::ModuleRegistry;
use crate::reader::Symbol;
use crate::scope::{BindingTable, Phase, Resolution};

pub struct TopLevelNames {
    table: BindingTable,
    modules: ModuleRegistry,
}

impl TopLevelNames {
    pub(super) fn new(table: BindingTable, modules: ModuleRegistry) -> Self {
        Self { table, modules }
    }

    pub fn resolve(&self, module: ModuleId, name: &str) -> Option<BindingId> {
        let scopes = self.modules.get(module).scopes().set();
        let symbol = Symbol::with_scopes(name, scopes);
        let names = self.table.visible_names();
        let candidates = names.largest_candidates(&symbol, Namespace::Value, Phase::Runtime);
        match candidates.resolution() {
            Resolution::Bound(binding) => Some(binding),
            Resolution::Unbound | Resolution::Ambiguous(_) => None,
        }
    }
}
