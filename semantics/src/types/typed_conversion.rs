use super::texts::HeldText;
use super::ty::Type;
use crate::core::BindingId;

#[derive(Clone)]
pub struct TypedConversion {
    pub enum_binding: BindingId,
    pub variant: usize,
    pub error: Type,
}

impl TypedConversion {
    pub fn converts(&self, error: &Type) -> bool {
        self.error == *error
    }

    pub fn converts_the_text_of(&self, error: &Type) -> bool {
        HeldText::new(&self.error).alike() == HeldText::new(error).alike()
    }
}

#[cfg(test)]
mod tests {
    use super::TypedConversion;
    use crate::core::{BindingId, PrimitiveType};
    use crate::types::Type;

    #[test]
    fn a_conversion_converts_only_its_own_error() {
        let conversion = TypedConversion {
            enum_binding: BindingId::from_index(0),
            variant: 0,
            error: Type::Primitive(PrimitiveType::String),
        };
        assert!(conversion.converts(&Type::Primitive(PrimitiveType::String)));
        assert!(!conversion.converts(&Type::unit()));
    }
}
