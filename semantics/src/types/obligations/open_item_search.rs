use crate::types::ty::{Bound, Type, TypeVar};
use crate::types::unifier::Unifier;

pub(in crate::types) struct OpenItemSearch<'u> {
    unifier: &'u Unifier,
}

impl<'u> OpenItemSearch<'u> {
    pub(in crate::types) fn new(unifier: &'u Unifier) -> Self {
        Self { unifier }
    }

    pub(in crate::types) fn variable(&self, bound: &Bound) -> Option<TypeVar> {
        let argument = self
            .unifier
            .substitution()
            .resolve(bound.argument.as_ref()?);
        self.open_variable(&argument)
    }

    fn open_variable(&self, value: &Type) -> Option<TypeVar> {
        match value {
            Type::Var(var) if self.unifier.substitution().literal_kind(*var).is_none() => {
                Some(*var)
            }
            _ => (value.parts().into_iter()).find_map(|part| self.open_variable(part)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::OpenItemSearch;
    use crate::core::{BindingId, PrimitiveType};
    use crate::types::ty::{Bound, Type, TypeVar};
    use crate::types::unifier::{LiteralKind, Unifier};

    struct SearchFixture {
        unifier: Unifier,
    }

    impl SearchFixture {
        const TRAIT: BindingId = BindingId::from_index(0);
        const LIST: BindingId = BindingId::from_index(1);

        fn new() -> Self {
            Self {
                unifier: Unifier::default(),
            }
        }

        fn found(&self, argument: Type) -> Option<TypeVar> {
            let bound = Bound::with_argument(Self::TRAIT, argument);
            OpenItemSearch::new(&self.unifier).variable(&bound)
        }

        fn variable(value: &Type) -> TypeVar {
            let Type::Var(var) = value else {
                panic!("a fresh type is a variable");
            };
            *var
        }
    }

    #[test]
    fn a_variable_inside_the_argument_is_the_open_item() {
        let mut fixture = SearchFixture::new();
        let open = fixture.unifier.variables().fresh();
        let list = Type::Named(SearchFixture::LIST, vec![open.clone()]);
        assert_eq!(fixture.found(list), Some(SearchFixture::variable(&open)));
    }

    #[test]
    fn a_literal_is_no_open_item() {
        let mut fixture = SearchFixture::new();
        let literal = fixture
            .unifier
            .variables()
            .fresh_literal(LiteralKind::Integer);
        assert_eq!(fixture.found(literal), None);
    }

    #[test]
    fn a_known_argument_has_no_open_item() {
        let fixture = SearchFixture::new();
        assert_eq!(fixture.found(Type::Primitive(PrimitiveType::Bool)), None);
    }
}
