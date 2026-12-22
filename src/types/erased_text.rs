use super::ty::Type;
use crate::core::PrimitiveType;

pub(super) struct ErasedText;

impl ErasedText {
    pub(super) fn of(written: &Type) -> Type {
        match written {
            Type::Primitive(PrimitiveType::String | PrimitiveType::Str) => Type::str_ref(),
            Type::Ref(_, inner) if Self::is_text(inner) => Type::str_ref(),
            Type::Ref(lifetime, inner) => Type::Ref(*lifetime, Box::new(Self::of(inner))),
            Type::Named(binding, arguments) => {
                Type::Named(*binding, arguments.iter().map(Self::of).collect())
            }
            other => other.clone(),
        }
    }

    fn is_text(written: &Type) -> bool {
        match written {
            Type::Primitive(PrimitiveType::String | PrimitiveType::Str) => true,
            Type::Ref(_, inner) => Self::is_text(inner),
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ErasedText;
    use crate::core::{BindingId, PrimitiveType};
    use crate::types::ty::Type;

    struct TextFixture;

    impl TextFixture {
        const PAIR: BindingId = BindingId::from_index(0);

        fn owned() -> Type {
            Type::Primitive(PrimitiveType::String)
        }

        fn pair(first: Type) -> Type {
            Type::Named(Self::PAIR, vec![first, Type::bool()])
        }
    }

    #[test]
    fn owned_text_and_a_view_inside_a_type_erase_alike() {
        let owned = ErasedText::of(&TextFixture::pair(TextFixture::owned()));
        let view = ErasedText::of(&TextFixture::pair(Type::str_ref()));
        assert!(owned == view);
    }

    #[test]
    fn a_view_behind_another_layer_erases_to_the_view() {
        let layered = Type::shared(Type::str_ref());
        assert!(ErasedText::of(&layered) == Type::str_ref());
    }

    #[test]
    fn a_borrow_of_another_type_stays_a_borrow() {
        let borrow = Type::shared(Type::bool());
        assert!(ErasedText::of(&borrow) == borrow);
    }
}
