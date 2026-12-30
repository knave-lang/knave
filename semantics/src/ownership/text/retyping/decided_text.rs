use crate::core::PrimitiveType;
use crate::ownership::text::representation::Representation;
use crate::types::Type;

pub struct DecidedText<'t> {
    text: &'t Type,
}

impl<'t> DecidedText<'t> {
    pub fn of(candidate: &'t Type) -> Option<Self> {
        let referent = Self::shared_referent(candidate);
        matches!(
            referent,
            Type::Primitive(PrimitiveType::Str | PrimitiveType::String)
        )
        .then_some(Self { text: candidate })
    }

    pub fn held_as(&self, decided: Representation) -> Type {
        match decided {
            Representation::Owned => Self::owned(self.text),
            Representation::View | Representation::StaticView => {
                Self::referring(self.text, PrimitiveType::Str)
            }
            Representation::Lent => Self::referring(self.text, PrimitiveType::String),
            Representation::Mixed
            | Representation::LentMixed
            | Representation::Mutable
            | Representation::Generic => self.text.clone(),
        }
    }

    fn shared_referent(candidate: &Type) -> &Type {
        match candidate {
            Type::Ref(_, inner) => Self::shared_referent(inner),
            other => other,
        }
    }

    fn owned(text: &Type) -> Type {
        match text {
            Type::Ref(_, inner) if **inner == Type::Primitive(PrimitiveType::Str) => {
                Type::Primitive(PrimitiveType::String)
            }
            Type::Ref(lifetime, inner) => Type::Ref(*lifetime, Box::new(Self::owned(inner))),
            _ => Type::Primitive(PrimitiveType::String),
        }
    }

    fn referring(text: &Type, referent: PrimitiveType) -> Type {
        match text {
            Type::Ref(lifetime, inner) if inner.is_reference() => {
                Type::Ref(*lifetime, Box::new(Self::referring(inner, referent)))
            }
            Type::Ref(lifetime, _) => Type::Ref(*lifetime, Box::new(Type::Primitive(referent))),
            _ => Type::shared(Type::Primitive(referent)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::DecidedText;
    use crate::core::PrimitiveType;
    use crate::ownership::text::representation::Representation;
    use crate::types::Type;

    const OWNED: Type = Type::Primitive(PrimitiveType::String);

    struct Written(Type);

    impl Written {
        fn held_as(&self, decided: Representation) -> Type {
            DecidedText::of(&self.0)
                .expect("the type is text")
                .held_as(decided)
        }
    }

    #[test]
    fn a_view_decided_owned_loses_its_reference() {
        let view = Written(Type::str_ref());
        assert_eq!(view.held_as(Representation::Owned), OWNED);
    }

    #[test]
    fn owned_text_decided_a_view_gains_a_reference() {
        let owned = Written(OWNED);
        assert_eq!(owned.held_as(Representation::View), Type::str_ref());
    }

    #[test]
    fn lent_text_decided_a_view_refers_to_a_str() {
        let lent = Written(Type::shared(OWNED));
        assert_eq!(lent.held_as(Representation::View), Type::str_ref());
    }

    #[test]
    fn a_view_decided_lent_refers_to_owned_text() {
        let view = Written(Type::str_ref());
        assert_eq!(view.held_as(Representation::Lent), Type::shared(OWNED));
    }

    #[test]
    fn a_reference_around_a_view_stays_when_the_text_is_decided() {
        let behind = Written(Type::shared(Type::str_ref()));
        assert_eq!(behind.held_as(Representation::Owned), Type::shared(OWNED));
        assert_eq!(
            behind.held_as(Representation::Lent),
            Type::shared(Type::shared(OWNED))
        );
    }

    #[test]
    fn a_mutable_place_keeps_its_type() {
        let owned = Written(OWNED);
        assert_eq!(owned.held_as(Representation::Mutable), OWNED);
    }

    #[test]
    fn a_number_is_no_text() {
        assert!(DecidedText::of(&Type::Primitive(PrimitiveType::I64)).is_none());
    }
}
