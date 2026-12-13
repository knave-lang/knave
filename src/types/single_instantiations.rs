use rustc_hash::FxHashMap;

use super::ty::{GenericId, Type};
use crate::core::BindingId;

#[derive(Clone, Debug, Default)]
pub struct SingleInstantiations(FxHashMap<BindingId, FxHashMap<GenericId, Type>>);

impl SingleInstantiations {
    pub fn new(substitutions: FxHashMap<BindingId, FxHashMap<GenericId, Type>>) -> Self {
        Self(substitutions)
    }

    pub fn type_of(&self, function: BindingId, generic: GenericId) -> Option<&Type> {
        self.0.get(&function)?.get(&generic)
    }
}
