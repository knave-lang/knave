use std::cell::RefCell;
use std::rc::Rc;

use rustc_hash::{FxHashMap, FxHashSet};

use super::definition_stores::DefinitionStores;
use crate::core::BindingId;

#[derive(Default)]
pub(super) struct RememberedStores {
    by_definition: RefCell<FxHashMap<BindingId, Rc<DefinitionStores>>>,
    remembered: RefCell<Vec<BindingId>>,
    read: RefCell<FxHashSet<BindingId>>,
}

impl RememberedStores {
    pub(super) fn of(&self, definition: BindingId) -> Option<Rc<DefinitionStores>> {
        let known = self.by_definition.borrow().get(&definition).cloned();
        if known.is_some() {
            self.read.borrow_mut().insert(definition);
        }
        known
    }

    pub(super) fn remember(&self, definition: BindingId, stores: &Rc<DefinitionStores>) {
        let mut known = self.by_definition.borrow_mut();
        known.insert(definition, Rc::clone(stores));
        self.remembered.borrow_mut().push(definition);
    }

    pub(super) fn settle(
        &self,
        definition: BindingId,
        find: impl Fn() -> DefinitionStores,
    ) -> Rc<DefinitionStores> {
        let mut assumed = Rc::new(DefinitionStores::default());
        loop {
            let before = self.remembered.borrow().len();
            self.remember(definition, &assumed);
            self.read.borrow_mut().remove(&definition);
            let found = Rc::new(find());
            let depends_on_itself = self.read.borrow().contains(&definition);
            if !depends_on_itself || found.flows == assumed.flows {
                return found;
            }
            self.forget_since(before);
            assumed = found;
        }
    }

    fn forget_since(&self, before: usize) {
        let mut known = self.by_definition.borrow_mut();
        for definition in self.remembered.borrow_mut().drain(before..) {
            known.remove(&definition);
        }
    }
}
