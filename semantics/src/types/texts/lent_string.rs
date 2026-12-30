use crate::core::PrimitiveType;
use crate::types::ty::Type;

pub struct LentString<'t>(&'t Type);

impl<'t> LentString<'t> {
    pub fn new(ty: &'t Type) -> Self {
        Self(ty)
    }

    pub fn viewed(&self) -> Option<Type> {
        let Type::Ref(lifetime, inner) = self.0 else {
            return None;
        };
        let viewed = match &**inner {
            Type::Primitive(PrimitiveType::String) => Type::Primitive(PrimitiveType::Str),
            nested => Self(nested).viewed()?,
        };
        Some(Type::Ref(*lifetime, Box::new(viewed)))
    }
}

#[cfg(test)]
mod tests {
    use super::LentString;
    use crate::core::PrimitiveType;
    use crate::types::ty::Type;

    #[test]
    fn a_string_behind_references_is_viewed_behind_the_same_references() {
        let string = Type::shared(Type::shared(Type::Primitive(PrimitiveType::String)));
        let view = Type::shared(Type::shared(Type::Primitive(PrimitiveType::Str)));
        assert_eq!(LentString::new(&string).viewed(), Some(view));
    }

    #[test]
    fn owned_text_and_other_references_have_no_view() {
        let owned = Type::Primitive(PrimitiveType::String);
        assert_eq!(LentString::new(&owned).viewed(), None);
        assert_eq!(LentString::new(&Type::shared(Type::unit())).viewed(), None);
    }
}
