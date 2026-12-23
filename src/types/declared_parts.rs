use rustc_hash::FxHashMap;

use super::ty::{GenericId, GenericParam, Type};
use crate::core::BindingId;

pub struct DeclaredParts<'a> {
    owner: BindingId,
    parameters: &'a [GenericParam],
    types: Vec<&'a Type>,
}

impl<'a> DeclaredParts<'a> {
    pub fn new(owner: BindingId, parameters: &'a [GenericParam], types: Vec<&'a Type>) -> Self {
        Self {
            owner,
            parameters,
            types,
        }
    }

    pub fn types(&self) -> &[&'a Type] {
        &self.types
    }

    pub fn holder(&self) -> Type {
        let parameters = self.parameters.iter().map(|param| Type::Generic(param.id));
        Type::Named(self.owner, parameters.collect())
    }

    pub fn arguments<T: Clone>(&self, used: &[T]) -> FxHashMap<GenericId, T> {
        (self.parameters.iter().map(|param| param.id))
            .zip(used.iter().cloned())
            .collect()
    }
}
