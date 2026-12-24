use rustc_hash::FxHashMap;

use super::ty::{GenericId, Type};

#[derive(Clone, Debug, Default)]
pub struct SingleInstantiations(FxHashMap<GenericId, Type>);

impl SingleInstantiations {
    pub fn new(substitution: FxHashMap<GenericId, Type>) -> Self {
        Self(substitution)
    }

    pub fn type_of(&self, generic: GenericId) -> Option<&Type> {
        self.0.get(&generic)
    }

    pub fn known_type(&self, ty: &Type) -> Type {
        ty.substitute(&self.0)
    }
}
