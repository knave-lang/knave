use rustc_hash::FxHashMap;

use crate::core::BindingId;
use crate::types::ClosureKind;

#[derive(Clone, Default, PartialEq)]
pub struct KindMap {
    kinds: FxHashMap<BindingId, ClosureKind>,
}

impl KindMap {
    pub fn kind(&self, binding: BindingId) -> ClosureKind {
        self.get(binding).unwrap_or(ClosureKind::Fn)
    }

    pub fn get(&self, binding: BindingId) -> Option<ClosureKind> {
        self.kinds.get(&binding).copied()
    }

    pub fn insert(&mut self, binding: BindingId, kind: ClosureKind) {
        self.kinds.insert(binding, kind);
    }

    pub fn raise(&mut self, binding: BindingId, kind: ClosureKind) {
        self.insert(binding, self.kind(binding).max(kind));
    }

    pub fn agrees_with(&self, other: &KindMap) -> bool {
        self.kinds
            .keys()
            .chain(other.kinds.keys())
            .all(|binding| self.kind(*binding) == other.kind(*binding))
    }
}

impl From<FxHashMap<BindingId, ClosureKind>> for KindMap {
    fn from(kinds: FxHashMap<BindingId, ClosureKind>) -> Self {
        Self { kinds }
    }
}
