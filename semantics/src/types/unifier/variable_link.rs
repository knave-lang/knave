use std::cell::Cell;

use crate::types::ty::{Type, TypeVar};

#[derive(Default)]
pub(in crate::types) struct VariableLink {
    binding: Option<Type>,
    shortcut: Cell<Option<TypeVar>>,
}

impl VariableLink {
    pub(in crate::types) fn bind(&mut self, value: Type) {
        self.binding = Some(value);
    }

    pub(super) fn binding(&self) -> Option<&Type> {
        self.binding.as_ref()
    }

    pub(super) fn next(&self) -> Option<TypeVar> {
        self.shortcut.get().or(match &self.binding {
            Some(Type::Var(next)) => Some(*next),
            _ => None,
        })
    }

    pub(super) fn shorten_to(&self, last: TypeVar) {
        self.shortcut.set(Some(last));
    }
}
