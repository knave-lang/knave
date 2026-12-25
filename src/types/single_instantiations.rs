use rustc_hash::{FxHashMap, FxHashSet};

use super::ty::{GenericId, Type};

#[derive(Clone, Debug, Default)]
pub struct SingleInstantiations {
    types: FxHashMap<GenericId, Type>,
    undecided: FxHashSet<GenericId>,
}

impl SingleInstantiations {
    pub fn new(types: FxHashMap<GenericId, Type>, undecided: FxHashSet<GenericId>) -> Self {
        Self { types, undecided }
    }

    pub fn settled(&self, ty: &Type) -> Type {
        ty.substitute(&self.types)
    }

    pub fn type_of(&self, generic: GenericId) -> Option<&Type> {
        self.types.get(&generic)
    }

    pub fn is_undecided(&self, generic: GenericId) -> bool {
        self.undecided.contains(&generic)
    }
}
