use rustc_hash::FxHashMap;

use crate::core::BindingId;
use crate::types::ty::{GenericId, GenericParam, Type};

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
        Type::Named(self.owner, self.generics().map(Type::Generic).collect())
    }

    pub fn generics(&self) -> impl Iterator<Item = GenericId> {
        self.parameters.iter().map(|param| param.id)
    }

    pub fn arguments<T: Clone>(&self, used: &[T]) -> FxHashMap<GenericId, T> {
        (self.generics()).zip(used.iter().cloned()).collect()
    }
}
