use rustc_hash::{FxHashMap, FxHashSet};

use crate::core::BindingId;
use crate::types::ty::{GenericId, Type};

#[derive(Clone, Debug, Default)]
pub struct SingleInstantiations {
    types: FxHashMap<GenericId, Type>,
    undecided: FxHashSet<GenericId>,
    pinned: FxHashSet<BindingId>,
}

impl SingleInstantiations {
    pub fn new(types: FxHashMap<GenericId, Type>, undecided: FxHashSet<GenericId>) -> Self {
        Self {
            types,
            undecided,
            pinned: FxHashSet::default(),
        }
    }

    pub fn with_pinned(self, pinned: FxHashSet<BindingId>) -> Self {
        Self { pinned, ..self }
    }

    pub fn type_of(&self, generic: GenericId) -> Option<&Type> {
        self.types.get(&generic)
    }

    pub fn is_pinned(&self, function: BindingId) -> bool {
        self.pinned.contains(&function)
    }

    pub fn settle_references_of(&self, ty: &Type) -> bool {
        match ty.innermost_referent() {
            Type::Generic(generic) => self.types.contains_key(generic),
            _ => true,
        }
    }

    pub fn instantiated(&self, ty: &Type) -> Type {
        ty.substitute(&self.types)
    }

    pub fn is_undecided(&self, generic: GenericId) -> bool {
        self.undecided.contains(&generic)
    }
}
