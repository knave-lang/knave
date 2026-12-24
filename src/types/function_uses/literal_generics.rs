use crate::core::PrimitiveType;
use crate::types::ty::{GenericId, Type};

pub(in crate::types) struct LiteralGenerics {
    defaults: Vec<(GenericId, PrimitiveType)>,
}

impl LiteralGenerics {
    pub(in crate::types) fn new(defaults: Vec<(GenericId, PrimitiveType)>) -> Self {
        Self { defaults }
    }

    pub(in crate::types) fn is_empty(&self) -> bool {
        self.defaults.is_empty()
    }

    pub(in crate::types) fn iter(&self) -> impl Iterator<Item = GenericId> {
        self.defaults.iter().map(|(generic, _)| *generic)
    }

    pub(in crate::types) fn contains(&self, generic: GenericId) -> bool {
        self.iter().any(|literal| literal == generic)
    }

    pub(in crate::types) fn defaults_to(&self, generic: GenericId, ty: &Type) -> bool {
        (self.defaults.iter())
            .any(|(literal, default)| *literal == generic && *ty == Type::Primitive(*default))
    }
}

#[cfg(test)]
mod tests {
    use super::LiteralGenerics;
    use crate::core::PrimitiveType;
    use crate::types::{GenericId, Type};

    struct IntegerLiteral;

    impl IntegerLiteral {
        const LITERAL: usize = 0;
        const OTHER: usize = 1;

        fn generics() -> LiteralGenerics {
            LiteralGenerics::new(vec![(GenericId::new(Self::LITERAL), PrimitiveType::I64)])
        }

        fn defaults_to(index: usize, primitive: PrimitiveType) -> bool {
            Self::generics().defaults_to(GenericId::new(index), &Type::Primitive(primitive))
        }
    }

    #[test]
    fn a_function_with_a_literal_holds_one() {
        assert!(!IntegerLiteral::generics().is_empty());
    }

    #[test]
    fn a_literal_defaults_to_its_default_type() {
        assert!(IntegerLiteral::defaults_to(
            IntegerLiteral::LITERAL,
            PrimitiveType::I64
        ));
    }

    #[test]
    fn a_literal_does_not_default_to_another_type() {
        assert!(!IntegerLiteral::defaults_to(
            IntegerLiteral::LITERAL,
            PrimitiveType::U8
        ));
    }

    #[test]
    fn another_type_parameter_has_no_default() {
        assert!(!IntegerLiteral::defaults_to(
            IntegerLiteral::OTHER,
            PrimitiveType::I64
        ));
    }
}
