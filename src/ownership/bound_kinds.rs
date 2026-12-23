use super::given_kinds::GivenKinds;
use super::kind_map::KindMap;
use crate::core::BindingId;

#[derive(Clone, Default)]
pub(super) struct BoundKinds {
    named: KindMap,
    taken: KindMap,
}

impl BoundKinds {
    pub(super) fn insert(&mut self, binding: BindingId, kinds: GivenKinds) {
        self.named.insert(binding, kinds.named);
        self.taken.insert(binding, kinds.taken);
    }

    pub(super) fn get(&self, binding: BindingId) -> Option<GivenKinds> {
        Some(GivenKinds {
            named: self.named.get(binding)?,
            taken: self.taken.get(binding)?,
        })
    }

    pub(super) fn agree_with(&self, other: &Self) -> bool {
        self.named.agrees_with(&other.named) && self.taken.agrees_with(&other.taken)
    }
}
