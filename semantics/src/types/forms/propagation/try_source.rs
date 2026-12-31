use crate::core::{BindingArena, BindingId};
use crate::types::declarations::TypeDeclarations;
use crate::types::ty::Type;

enum TrySourceKind {
    Result { error: Type },
    Option,
}

pub(in crate::types) struct TrySource {
    kind: TrySourceKind,
    binding: BindingId,
    value: Type,
}

impl TrySource {
    pub(in crate::types) fn of(operand: &Type, types: &TypeDeclarations) -> Option<Self> {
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

    pub(in crate::types) fn result(binding: BindingId, value: Type, error: Type) -> Self {
        Self {
            kind: TrySourceKind::Result { error },
            binding,
            value,
        }
    }

    pub(in crate::types) fn returned_with(&self, value: Type) -> Type {
        match &self.kind {
            TrySourceKind::Result { error } => {
                Type::Named(self.binding, vec![value, error.clone()])
            }
            TrySourceKind::Option => Type::Named(self.binding, vec![value]),
        }
    }

    pub(in crate::types) fn result_error(&self) -> Option<&Type> {
        match &self.kind {
            TrySourceKind::Result { error } => Some(error),
            TrySourceKind::Option => None,
        }
    }

    pub(in crate::types) fn needed(&self, bindings: &BindingArena) -> String {
        let name = bindings.get(self.binding).name();
        match self.kind {
            TrySourceKind::Result { .. } => {
                format!("`{name}` whose error can hold this value's error")
            }
            TrySourceKind::Option => format!("`{name}`"),
        }
    }

    pub(in crate::types) fn into_value(self) -> Type {
        self.value
    }
}

#[cfg(test)]
mod tests {
    use super::TrySource;
    use crate::types::Type;
    use crate::types::declarations::DeclarationsFixture;

    struct OperandFixture {
        declarations: DeclarationsFixture,
    }

    impl OperandFixture {
        const SOURCE: &str = "
            (defenum (either a b) (left a) (right b))
            (defenum (kept a) (whole a) (halves a a))
            (defn main ())";

        fn new() -> Self {
            Self {
                declarations: DeclarationsFixture::new(Self::SOURCE),
            }
        }

        fn unwraps(&self, name: &str, arguments: usize) -> bool {
            let operand = Type::Named(
                self.declarations.type_named(name),
                vec![Type::bool(); arguments],
            );
            TrySource::of(&operand, self.declarations.types()).is_some()
        }
    }

    #[test]
    fn an_enum_that_only_counts_its_arguments_like_a_result_is_not_unwrapped() {
        assert!(!OperandFixture::new().unwraps("either", 2));
    }

    #[test]
    fn an_enum_that_only_counts_its_arguments_like_an_option_is_not_unwrapped() {
        assert!(!OperandFixture::new().unwraps("kept", 1));
    }
}
