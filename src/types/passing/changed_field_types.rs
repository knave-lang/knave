use crate::types::ty::{Type, TypeVar};
use crate::types::unifier::Unifier;

#[derive(Default)]
pub(in crate::types) struct ChangedFieldTypes {
    types: Vec<Type>,
}

impl ChangedFieldTypes {
    pub(in crate::types) fn note(&mut self, changed: &Type) {
        self.types.push(changed.clone());
    }

    pub(in crate::types) fn include(&self, var: TypeVar, unifier: &Unifier) -> bool {
        (self.types.iter()).any(|changed| unifier.shallow(changed) == Type::Var(var))
    }

    pub(in crate::types) fn clear(&mut self) {
        self.types.clear();
    }
}
