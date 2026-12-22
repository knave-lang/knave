use crate::core::PrimitiveType;
use crate::types::Type;

pub struct ViewedText;

impl ViewedText {
    pub fn of(ty: &Type) -> Type {
        match ty {
            Type::Primitive(PrimitiveType::String) => Type::Primitive(PrimitiveType::Str),
            Type::Ref(lifetime, inner) => Type::Ref(*lifetime, Box::new(Self::of(inner))),
            other => other.clone(),
        }
    }
}
