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
    names: Vec<(ModuleId, Rc<FxHashSet<String>>)>,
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
        self.names = (self.by_module.modules())
            .map(|module| (module, Rc::new(self.names_of(module))))
            .collect();
    }

    fn names_of(&self, module: ModuleId) -> FxHashSet<String> {
        (self.in_module(module).iter())
            .map(|binding| self.by_binding[binding].name.clone())
            .collect()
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
        (self.names.iter())
            .find(|(named, _)| *named == module)
            .map(|(_, names)| Rc::clone(names))
            .unwrap_or_default()
    }

    pub fn by_module(&self) -> &ModuleItems {
        &self.by_module
    }
}
