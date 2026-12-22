use super::ty::Type;
use crate::core::PrimitiveType;

pub(super) struct ErasedText;

impl ErasedText {
    const ERASED: Type = Type::Primitive(PrimitiveType::Str);

    pub(super) fn of(written: &Type) -> Type {
        match written {
            Type::Primitive(PrimitiveType::String) => Self::ERASED,
            Type::Ref(lifetime, inner) => match Self::of(inner) {
                Self::ERASED => Self::ERASED,
                referent => Type::Ref(*lifetime, Box::new(referent)),
            },
            Type::Named(binding, arguments) => {
                Type::Named(*binding, arguments.iter().map(Self::of).collect())
            }
            other => other.clone(),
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
    fn a_borrow_of_another_type_stays_a_borrow() {
        let borrow = Type::shared(Type::bool());
        assert!(ErasedText::of(&borrow) == borrow);
    }
}
