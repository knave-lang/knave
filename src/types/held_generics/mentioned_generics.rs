use crate::types::ty::Type;

pub struct MentionedGenerics<'t> {
    ty: &'t Type,
}

impl<'t> MentionedGenerics<'t> {
    pub fn of(ty: &'t Type) -> Self {
        Self { ty }
    }

    pub fn exist(&self) -> bool {
        matches!(self.ty, Type::Generic(_))
            || (self.ty.parts().into_iter()).any(|part| MentionedGenerics::of(part).exist())
    }
}

#[cfg(test)]
mod tests {
    use super::MentionedGenerics;
    use crate::types::{GenericId, Type};

    #[test]
    fn a_generic_under_a_reference_is_mentioned() {
        let borrowed = Type::shared(Type::Generic(GenericId::new(0)));
        assert!(MentionedGenerics::of(&borrowed).exist());
    }

    #[test]
    fn a_concrete_type_mentions_no_generic() {
        assert!(!MentionedGenerics::of(&Type::str_ref()).exist());
    }
}
