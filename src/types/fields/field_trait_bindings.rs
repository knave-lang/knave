use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::shared_field::SharedField;
use crate::core::BindingId;
use crate::types::ty::Bound;

#[derive(Default)]
pub struct FieldTraitBindings {
    by_field: FxHashMap<Rc<str>, SharedField>,
    by_binding: FxHashMap<BindingId, Rc<str>>,
}

impl FieldTraitBindings {
    pub fn record(&mut self, field: Rc<str>, shared: SharedField) {
        (self.by_binding).insert(shared.trait_binding(), Rc::clone(&field));
        self.by_field.insert(field, shared);
    }

    pub fn trait_of(&self, field: &str) -> Option<BindingId> {
        self.shared(field).map(SharedField::trait_binding)
    }

    pub(in crate::types) fn shared(&self, field: &str) -> Option<&SharedField> {
        self.by_field.get(field)
    }

    pub fn field_of(&self, binding: BindingId) -> Option<&Rc<str>> {
        self.by_binding.get(&binding)
    }

    pub fn is_field_bound(&self, bound: &Bound) -> bool {
        self.by_binding.contains_key(&bound.binding)
    }

    pub fn is_empty(&self) -> bool {
        self.by_field.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = (&Rc<str>, BindingId)> {
        (self.by_field.iter()).map(|(field, shared)| (field, shared.trait_binding()))
    }
}
