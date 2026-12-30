use crate::core::PrimitiveType;
use crate::types::ty::Type;

#[derive(Default)]
pub struct TextErasure {
    active: bool,
}

impl TextErasure {
    pub(in crate::types) fn begin(&mut self) {
        self.active = true;
    }

    pub(in crate::types) fn finish(&mut self) {
        self.active = false;
    }

    pub(in crate::types) fn erases(
        &self,
        expected: &Type,
        found: &Type,
        shallow: impl Fn(&Type) -> Type + Copy,
    ) -> bool {
        self.active && Self::is_text(expected, shallow) && Self::is_text(found, shallow)
    }

    fn is_text(candidate: &Type, shallow: impl Fn(&Type) -> Type + Copy) -> bool {
        match candidate {
            Type::Primitive(PrimitiveType::Str | PrimitiveType::String) => true,
            Type::Ref(_, referent) => Self::is_text(referent, shallow),
            Type::Var(_) => match shallow(candidate) {
                Type::Var(_) => false,
                settled => Self::is_text(&settled, shallow),
            },
            _ => false,
        }
    }
}
