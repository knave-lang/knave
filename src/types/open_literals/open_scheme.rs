mod reopened_numbers;

use rustc_hash::FxHashMap;

use self::reopened_numbers::ReopenedNumbers;
use super::literal_kind::LiteralKind;
use crate::types::ty::{GenericId, GenericParam, Scheme, Type, TypeVar};

#[derive(Clone)]
pub struct OpenScheme {
    scheme: Scheme,
    literals: FxHashMap<GenericId, LiteralKind>,
    numbers_in_bounds: Vec<TypeVar>,
}

impl OpenScheme {
    pub(in crate::types) fn written(
        scheme: Scheme,
        literals: FxHashMap<GenericId, LiteralKind>,
    ) -> Self {
        let params = (scheme.params.into_iter())
            .map(|param| Self::unbounded_literal(param, &literals))
            .collect();
        Self {
            scheme: Scheme { params, ..scheme },
            literals,
            numbers_in_bounds: Vec::new(),
        }
    }

    pub(in crate::types) fn inferred(
        scheme: Scheme,
        literals: FxHashMap<GenericId, LiteralKind>,
    ) -> Self {
        let mut open = Self::written(scheme, literals);
        let mut numbers = ReopenedNumbers::default();
        let bounds = (open.scheme.params.iter_mut()).flat_map(|param| &mut param.bounds);
        for argument in bounds.filter_map(|bound| bound.argument.as_mut()) {
            *argument = numbers.reopen(argument);
        }
        open.numbers_in_bounds = numbers.into_variables();
        open
    }

    pub(in crate::types) fn params(&self) -> &[GenericParam] {
        &self.scheme.params
    }

    pub(in crate::types) fn literal_kind(&self, generic: GenericId) -> Option<LiteralKind> {
        self.literals.get(&generic).copied()
    }

    pub(in crate::types) fn with_numbers(&self, mut fresh: impl FnMut() -> Type) -> Scheme {
        let numbers = (self.numbers_in_bounds.iter())
            .map(|number| (*number, fresh()))
            .collect();
        let mut scheme = self.scheme.clone();
        for bound in scheme.params.iter_mut().flat_map(|param| &mut param.bounds) {
            *bound = bound.substituted_vars(&numbers);
        }
        scheme
    }

    fn unbounded_literal(
        param: GenericParam,
        literals: &FxHashMap<GenericId, LiteralKind>,
    ) -> GenericParam {
        if literals.contains_key(&param.id) {
            GenericParam {
                bounds: Vec::new(),
                ..param
            }
        } else {
            param
        }
    }
}

#[cfg(test)]
mod tests {
    use rustc_hash::FxHashMap;

    use super::OpenScheme;
    use crate::core::{BindingId, PrimitiveType};
    use crate::types::ty::{Bound, GenericId, GenericParam, Scheme, Type};

    struct BoundFixture;

    impl BoundFixture {
        const TRAIT: BindingId = BindingId::from_index(0);

        fn bounded_by_a_number() -> Scheme {
            let param = GenericParam {
                id: GenericId::new(0),
                name: "a".into(),
                bounds: vec![Bound::with_argument(Self::TRAIT, Self::number())],
            };
            Scheme {
                lifetimes: Vec::new(),
                body: Type::Generic(param.id),
                params: vec![param],
            }
        }

        fn number() -> Type {
            Type::Primitive(PrimitiveType::U8)
        }

        fn argument_for_callers(open: &OpenScheme) -> Option<Type> {
            let scheme = open.with_numbers(Type::unit);
            scheme.params[0].bounds[0].argument.clone()
        }
    }

    #[test]
    fn an_inferred_scheme_reopens_the_number_in_a_bound() {
        let scheme = BoundFixture::bounded_by_a_number();
        let open = OpenScheme::inferred(scheme, FxHashMap::default());
        let argument = BoundFixture::argument_for_callers(&open);
        assert_eq!(argument, Some(Type::unit()));
    }

    #[test]
    fn a_written_scheme_keeps_the_number_in_a_bound() {
        let scheme = BoundFixture::bounded_by_a_number();
        let open = OpenScheme::written(scheme, FxHashMap::default());
        let argument = BoundFixture::argument_for_callers(&open);
        assert_eq!(argument, Some(BoundFixture::number()));
    }
}
