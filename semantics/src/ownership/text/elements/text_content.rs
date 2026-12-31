use crate::core::PrimitiveType;
use crate::ownership::text::text_position::TextPositions;
use crate::types::Type;

pub struct TextContent<'t>(pub &'t Type);

impl TextContent<'_> {
    pub fn is_ruled_out(&self) -> bool {
        !matches!(
            self.0,
            Type::Var(_)
                | Type::Generic(_)
                | Type::Primitive(PrimitiveType::String | PrimitiveType::Str)
        ) && self.0.parts().all(|part| TextContent(part).is_ruled_out())
    }

    pub fn is_nested(&self) -> bool {
        match self.0 {
            Type::Ref(_, inner) | Type::Mut(_, inner) => TextContent(inner).is_nested(),
            _ => self.0.parts().any(TextPositions::holds_text),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::TextContent;
    use crate::core::{BindingId, PrimitiveType};
    use crate::types::{GenericId, Type};

    struct Holder;

    impl Holder {
        fn of(part: Type) -> Type {
            Type::Named(BindingId::from_index(1), vec![part])
        }

        fn number() -> Type {
            Type::Primitive(PrimitiveType::I64)
        }
    }

    #[test]
    fn only_a_type_that_no_caller_can_fill_rules_out_text() {
        assert!(TextContent(&Holder::of(Holder::number())).is_ruled_out());
        assert!(!TextContent(&Holder::of(Type::str_ref())).is_ruled_out());
        assert!(!TextContent(&Holder::of(Type::Generic(GenericId::new(0)))).is_ruled_out());
    }

    #[test]
    fn a_text_is_nested_only_inside_another_type() {
        assert!(TextContent(&Type::shared(Holder::of(Type::str_ref()))).is_nested());
        assert!(TextContent(&Type::mutable(Holder::of(Type::str_ref()))).is_nested());
        assert!(!TextContent(&Type::str_ref()).is_nested());
        assert!(!TextContent(&Holder::of(Holder::number())).is_nested());
    }
}
