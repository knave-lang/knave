use super::given_kinds::GivenKinds;
use super::kind_map::KindMap;
use crate::core::BindingId;

#[derive(Clone, Default)]
pub(in crate::ownership) struct BoundKinds {
    named: KindMap,
    taken: KindMap,
}

impl BoundKinds {
    pub(in crate::ownership) fn insert(&mut self, binding: BindingId, kinds: GivenKinds) {
        self.named.insert(binding, kinds.named);
        self.taken.insert(binding, kinds.taken);
    }

    pub(in crate::ownership) fn get(&self, binding: BindingId) -> Option<GivenKinds> {
        Some(GivenKinds {
            named: self.named.get(binding)?,
            taken: self.taken.get(binding)?,
        })
    }

    pub(in crate::ownership) fn agree_with(&self, other: &Self) -> bool {
        self.named.agrees_with(&other.named) && self.taken.agrees_with(&other.taken)
    }
}
