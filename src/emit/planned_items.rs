use rustc_hash::FxHashMap;

use super::item_info::ItemInfo;
use super::module_items::ModuleItems;
use crate::core::{BindingId, ModuleId};
use crate::types::PlacedCopies;

#[derive(Default)]
pub struct PlannedItems {
    by_binding: FxHashMap<BindingId, ItemInfo>,
    by_module: ModuleItems,
}

impl PlannedItems {
    pub fn insert(&mut self, binding: BindingId, info: ItemInfo) {
        self.by_binding.insert(binding, info);
    }

    pub fn group_by_module(&mut self, copies: &PlacedCopies) {
        self.by_module = ModuleItems::of(
            (self.by_binding.iter()).map(|(binding, info)| (*binding, info.module)),
            copies,
        );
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
