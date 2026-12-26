use std::cell::OnceCell;

use super::field_openness::FieldOpenness;
use super::private_structs::PrivateStructs;
use crate::core::{BindingId, FieldLabel};

pub struct SharedField {
    trait_binding: BindingId,
    declarers: Box<[BindingId]>,
    openness: OnceCell<FieldOpenness>,
}

impl SharedField {
    pub fn new(trait_binding: BindingId, declarers: Box<[BindingId]>) -> Self {
        Self {
            trait_binding,
            declarers,
            openness: OnceCell::new(),
        }
    }

    pub fn trait_binding(&self) -> BindingId {
        self.trait_binding
    }

    pub(in crate::types) fn is_shared_for(
        &self,
        label: &FieldLabel,
        private: &PrivateStructs,
    ) -> bool {
        self.is_open_to(label, private) || self.has_two_seen_by(label, private)
    }

    fn has_two_seen_by(&self, label: &FieldLabel, private: &PrivateStructs) -> bool {
        let mut seen = (self.declarers.iter()).filter(|declarer| !private.hide(**declarer, label));
        seen.next().is_some() && seen.next().is_some()
    }

    pub(in crate::types) fn is_partly_hidden(
        &self,
        label: &FieldLabel,
        private: &PrivateStructs,
    ) -> bool {
        !self.is_open_to(label, private)
            && (self.declarers.iter()).any(|declarer| private.hide(*declarer, label))
    }

    fn is_open_to(&self, label: &FieldLabel, private: &PrivateStructs) -> bool {
        (self.openness)
            .get_or_init(|| FieldOpenness::of(private.defining_ids(&self.declarers)))
            .includes(label)
    }
}
