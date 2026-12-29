use rustc_hash::FxHashMap;

use super::item_info::ItemInfo;
use super::module_items::ModuleItems;
use crate::core::{BindingId, ModuleId};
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

    pub fn iter(&self) -> impl Iterator<Item = (&BindingId, &ItemInfo)> {
        self.by_binding.iter()
    }

    pub fn in_module(&self, module: ModuleId) -> &[BindingId] {
        self.by_module.in_module(module)
    }

    pub fn by_module(&self) -> &ModuleItems {
        &self.by_module
    }
}
