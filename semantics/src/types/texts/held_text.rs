use super::lent_string::LentString;
use crate::core::PrimitiveType;
use crate::types::ty::Type;

pub struct HeldText<'t>(&'t Type);

impl<'t> HeldText<'t> {
    pub fn new(holder: &'t Type) -> Self {
        Self(holder)
    }

    pub fn alike(&self) -> Type {
        match Self::view_of_part(self.0) {
            Type::Primitive(PrimitiveType::Str) => Type::str_ref(),
            alike => alike,
        }
    }

    pub fn viewed(&self) -> Type {
        match self.0 {
            Type::Named(..) => self.0.map_parts(Self::view_of_part),
            Type::Ref(lifetime, inner) => {
                Type::Ref(*lifetime, Box::new(HeldText::new(inner).viewed()))
            }
            other => other.clone(),
        }
    }

    fn view_of_part(part: &Type) -> Type {
        match part {
            Type::Primitive(PrimitiveType::String) => Type::str_ref(),
            _ => LentString::new(part)
                .viewed()
                .unwrap_or_else(|| HeldText::new(part).viewed()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::HeldText;
    use crate::core::PrimitiveType;
    use crate::types::ty::Type;

    struct Holder;

    impl Holder {
        fn text() -> Type {
            Type::Primitive(PrimitiveType::String)
        }

        fn of(part: Type) -> Type {
            Type::Named(crate::core::BindingId::from_index(1), vec![part])
        }
    }

    #[test]
    fn owned_and_lent_parts_are_viewed_at_any_depth() {
        let viewed = Holder::of(Type::str_ref());
        let lent = Holder::of(Type::shared(Holder::text()));
        assert_eq!(HeldText::new(&Holder::of(Holder::text())).viewed(), viewed);
        assert_eq!(HeldText::new(&lent).viewed(), viewed);
        let nested = Type::shared(Holder::of(Holder::of(Holder::text())));
        assert_eq!(
            HeldText::new(&nested).viewed(),
            Type::shared(Holder::of(viewed))
        );
    }

    #[test]
    fn text_that_nothing_holds_keeps_its_type() {
        assert_eq!(HeldText::new(&Holder::text()).viewed(), Holder::text());
    }

    #[test]
    fn owned_and_bare_text_are_alike_to_a_view() {
        let bare = Type::Primitive(PrimitiveType::Str);
        assert_eq!(HeldText::new(&Holder::text()).alike(), Type::str_ref());
        assert_eq!(HeldText::new(&bare).alike(), Type::str_ref());
    }
}
