use std::rc::Rc;

use rustc_hash::{FxHashMap, FxHashSet};

use super::item_info::ItemInfo;
use super::plan::ModuleItems;
use crate::core::{BindingId, ModuleId};
use crate::types::PlacedCopies;

#[derive(Default)]
pub struct PlannedItems {
    by_binding: FxHashMap<BindingId, ItemInfo>,
    by_module: ModuleItems,
    names: FxHashMap<ModuleId, Rc<FxHashSet<String>>>,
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
        for info in self.by_binding.values() {
            let names = self.names.entry(info.module).or_default();
            Rc::make_mut(names).insert(info.name.clone());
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

    pub fn names_in(&self, module: ModuleId) -> Rc<FxHashSet<String>> {
        self.names.get(&module).cloned().unwrap_or_default()
    }

    pub fn by_module(&self) -> &ModuleItems {
        &self.by_module
    }
}
