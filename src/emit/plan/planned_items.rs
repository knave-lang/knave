use rustc_hash::FxHashMap;

use super::item_info::ItemInfo;
use crate::core::{BindingArena, BindingId, ModuleId};
use crate::emit::module_items::ModuleItems;
use crate::types::PlacedCopies;

pub struct PlannedItems {
    by_binding: FxHashMap<BindingId, ItemInfo>,
    by_module: ModuleItems,
}

impl PlannedItems {
    pub fn new(by_binding: FxHashMap<BindingId, ItemInfo>, copies: &PlacedCopies) -> Self {
        let modules = (by_binding.iter()).map(|(binding, info)| (*binding, info.module));
        Self {
            by_module: ModuleItems::of(modules, copies),
            by_binding,
        }
    }

    pub fn get(&self, binding: BindingId) -> Option<&ItemInfo> {
        self.by_binding.get(&binding)
    }

    pub fn rust_names<'n>(
        &'n self,
        bindings: &'n BindingArena,
    ) -> impl Iterator<Item = (&'n str, &'n str)> {
        (self.by_binding.iter())
            .map(|(binding, item)| (item.name.as_str(), bindings.get(*binding).name()))
    }

    pub fn in_module(&self, module: ModuleId) -> &[BindingId] {
        self.by_module.in_module(module)
    }

    pub fn described_in(&self, module: ModuleId) -> impl Iterator<Item = (BindingId, &ItemInfo)> {
        (self.in_module(module).iter()).map(|binding| (*binding, &self.by_binding[binding]))
    }

    pub fn by_module(&self) -> &ModuleItems {
        &self.by_module
    }
}
