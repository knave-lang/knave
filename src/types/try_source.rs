use super::declarations::TypeDeclarations;
use super::ty::Type;
use crate::core::BindingId;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum TrySourceKind {
    Result,
    Option,
}

pub(super) struct TrySource {
    pub(super) kind: TrySourceKind,
    pub(super) binding: BindingId,
    pub(super) value: Type,
    pub(super) error: Option<Type>,
}

impl TrySource {
    pub(super) fn of(operand: &Type, types: &TypeDeclarations) -> Option<Self> {
        let Type::Named(binding, arguments) = operand else {
            return None;
        };
        let definition = types.enums.get(*binding)?;
        if definition.is_result_shaped() && arguments.len() == 2 {
            return Some(Self {
                kind: TrySourceKind::Result,
                binding: *binding,
                value: arguments[0].clone(),
                error: Some(arguments[1].clone()),
            });
        }
        if definition.is_option_shaped() && arguments.len() == 1 {
            return Some(Self {
                kind: TrySourceKind::Option,
                binding: *binding,
                value: arguments[0].clone(),
                error: None,
            });
        }
        None
    }

    pub(super) fn returned_with(&self, value: Type) -> Type {
        match self.kind {
            TrySourceKind::Result => Type::Named(self.binding, vec![value, self.result_error()]),
            TrySourceKind::Option => Type::Named(self.binding, vec![value]),
        }
    }

    pub(super) fn result_error(&self) -> Type {
        self.error
            .clone()
            .expect("a result source carries an error type")
    }
}

impl TrySourceKind {
    pub(super) fn needed(self, name: &str) -> String {
        match self {
            TrySourceKind::Result => {
                format!("`{name}` whose error can hold this value's error")
            }
            TrySourceKind::Option => format!("`{name}`"),
        }
    }
}
