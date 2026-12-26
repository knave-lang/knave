use super::private_structs::PrivateStructs;
use crate::core::{BindingId, FieldLabel};

pub struct SharedField {
    trait_binding: BindingId,
    declarers: Box<[BindingId]>,
}

impl SharedField {
    const FEWEST_DECLARERS: usize = 2;

    pub fn new(trait_binding: BindingId, declarers: Box<[BindingId]>) -> Self {
        Self {
            trait_binding,
            declarers,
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
        self.declarers.len() - self.hidden_count(label, private) >= Self::FEWEST_DECLARERS
    }

    pub(in crate::types) fn is_partly_hidden(
        &self,
        label: &FieldLabel,
        private: &PrivateStructs,
    ) -> bool {
        self.hidden_count(label, private) > 0
    }

    fn hidden_count(&self, label: &FieldLabel, private: &PrivateStructs) -> usize {
        (self.declarers.iter())
            .filter(|declarer| private.hide(**declarer, label))
            .count()
    }
}
