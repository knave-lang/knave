use super::declarations::TypeDeclarations;
use super::ty::Type;
use crate::core::{BindingArena, BindingId};

enum TrySourceKind {
    Result { error: Type },
    Option,
}

pub(super) struct TrySource {
    kind: TrySourceKind,
    binding: BindingId,
    value: Type,
}

impl TrySource {
    pub(super) fn of(operand: &Type, types: &TypeDeclarations) -> Option<Self> {
        let Type::Named(binding, arguments) = operand else {
            return None;
        };
        let definition = types.enums.get(*binding)?;
        if definition.is_result_shaped() && arguments.len() == 2 {
            return Some(Self::result(
                *binding,
                arguments[0].clone(),
                arguments[1].clone(),
            ));
        }
        if definition.is_option_shaped() && arguments.len() == 1 {
            return Some(Self {
                kind: TrySourceKind::Option,
                binding: *binding,
                value: arguments[0].clone(),
            });
        }
        None
    }

    pub(super) fn result(binding: BindingId, value: Type, error: Type) -> Self {
        Self {
            kind: TrySourceKind::Result { error },
            binding,
            value,
        }
    }

    pub(super) fn returned_with(&self, value: Type) -> Type {
        match &self.kind {
            TrySourceKind::Result { error } => {
                Type::Named(self.binding, vec![value, error.clone()])
            }
            TrySourceKind::Option => Type::Named(self.binding, vec![value]),
        }
    }

    pub(super) fn result_error(&self) -> Option<&Type> {
        match &self.kind {
            TrySourceKind::Result { error } => Some(error),
            TrySourceKind::Option => None,
        }
    }

    pub(super) fn needed(&self, bindings: &BindingArena) -> String {
        let name = bindings.get(self.binding).name();
        match self.kind {
            TrySourceKind::Result { .. } => {
                format!("`{name}` whose error can hold this value's error")
            }
            TrySourceKind::Option => format!("`{name}`"),
        }
    }

    pub(super) fn into_value(self) -> Type {
        self.value
    }
}
