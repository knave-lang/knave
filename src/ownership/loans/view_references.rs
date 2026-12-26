use super::declared_parts::DeclaredParts;
use crate::types::{Lifetime, Type};

pub struct ViewReferences<'p> {
    parts: DeclaredParts<'p>,
    lifetime: Lifetime,
}

impl<'p> ViewReferences<'p> {
    pub fn lent_by(lifetime: Lifetime, parts: DeclaredParts<'p>) -> Self {
        Self { parts, lifetime }
    }

    pub fn are_all_that_hold_it(&self, declared: &Type, returned: &Type) -> bool {
        self.hold_all_loans_in(declared, returned) == Some(true)
    }

    fn hold_all_loans_in(&self, declared: &Type, returned: &Type) -> Option<bool> {
        match (declared, returned) {
            (
                Type::Ref(lifetime, inner) | Type::Mut(lifetime, inner),
                Type::Ref(_, referent) | Type::Mut(_, referent),
            ) => {
                let lends_a_view =
                    matches!(**inner, Type::Generic(_)) && referent.is_held_as_view();
                let own = (*lifetime == self.lifetime).then_some(lends_a_view);
                Self::both(own, self.hold_all_loans_in(inner, referent))
            }
            (Type::Named(named, arguments), Type::Named(_, instances)) => {
                let is_hidden =
                    self.lifetime == Lifetime::Elided && self.parts.hides_a_lifetime(*named);
                arguments
                    .iter()
                    .zip(instances)
                    .map(|(argument, instance)| self.hold_all_loans_in(argument, instance))
                    .fold(is_hidden.then_some(false), Self::both)
            }
            _ => None,
        }
    }

    fn both(first: Option<bool>, second: Option<bool>) -> Option<bool> {
        match (first, second) {
            (Some(first), Some(second)) => Some(first && second),
            _ => first.or(second),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ViewReferences;
    use crate::core::PrimitiveType;
    use crate::ownership::lambda_source::LambdaSource;
    use crate::ownership::loans::declared_parts::DeclaredParts;
    use crate::types::{GenericId, Lifetime, Type};

    struct ResultFixture {
        source: LambdaSource,
    }

    impl ResultFixture {
        fn new() -> Self {
            Self {
                source: LambdaSource::new(
                    "(defstruct label :text (ref str))
                    (defn main () (local label (->label :text \"a\")) (println 1))",
                ),
            }
        }

        fn holds_only_views(&self, declared: &Type, returned: &Type) -> bool {
            let parts = DeclaredParts::new(self.source.program());
            ViewReferences::lent_by(Lifetime::Elided, parts)
                .are_all_that_hold_it(declared, returned)
        }

        fn generic() -> Type {
            Type::Generic(GenericId::new(0))
        }

        fn view() -> Type {
            Type::Primitive(PrimitiveType::Str)
        }
    }

    #[test]
    fn a_reference_to_a_generic_that_is_text_holds_only_a_view() {
        let fixture = ResultFixture::new();
        let declared = Type::shared(ResultFixture::generic());
        assert!(fixture.holds_only_views(&declared, &Type::shared(ResultFixture::view())));
        assert!(!fixture.holds_only_views(&declared, &Type::shared(Type::unit())));
    }

    #[test]
    fn a_type_without_the_lifetime_holds_no_view() {
        let fixture = ResultFixture::new();
        assert!(!fixture.holds_only_views(&ResultFixture::generic(), &ResultFixture::view()));
    }

    #[test]
    fn a_reference_around_a_view_reference_holds_more_than_a_view() {
        let nested = |item| Type::shared(Type::shared(item));
        let declared = nested(ResultFixture::generic());
        assert!(!ResultFixture::new().holds_only_views(&declared, &nested(ResultFixture::view())));
    }

    #[test]
    fn a_struct_that_hides_the_lifetime_holds_more_than_a_view() {
        let fixture = ResultFixture::new();
        let label = &fixture.source.bound("label").ty;
        assert!(!fixture.holds_only_views(label, label));
    }
}
