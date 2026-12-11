use super::MapIterationTyping;
use crate::core::Expr;
use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::collection::Collection;
use crate::types::problems::TypeProblems;
use crate::types::synthetic_call::SyntheticCall;
use crate::types::synthetic_signature::SyntheticSignature;
use crate::types::synthetic_template::SyntheticTemplate;
use crate::types::ty::Type;
use crate::types::typed::TypedExpr;

enum MapSide {
    Keys,
    Values,
}

impl MapSide {
    fn item(&self, map: &Collection) -> Type {
        match self {
            Self::Keys => map.key().clone(),
            Self::Values => map.value().clone(),
        }
    }

    fn template(&self) -> &'static str {
        match self {
            Self::Keys => SyntheticTemplate::KEYS.text(),
            Self::Values => SyntheticTemplate::VALUES.text(),
        }
    }
}

pub(in crate::types) struct MapIteration<'e> {
    side: MapSide,
    arguments: &'e [Expr],
    span: Span,
}

impl<'e> MapIteration<'e> {
    pub(in crate::types) fn keys(arguments: &'e [Expr], span: Span) -> Self {
        Self::new(MapSide::Keys, arguments, span)
    }

    pub(in crate::types) fn values(arguments: &'e [Expr], span: Span) -> Self {
        Self::new(MapSide::Values, arguments, span)
    }

    fn new(side: MapSide, arguments: &'e [Expr], span: Span) -> Self {
        Self {
            side,
            arguments,
            span,
        }
    }

    pub(in crate::types) fn type_with<C: MapIterationTyping>(
        &self,
        context: &mut C,
        value: TypedExpr,
        map: Collection,
    ) -> Result<TypedExpr, Diagnostic> {
        if !self.arguments.is_empty() {
            let found = self.arguments.len();
            return Err(TypeProblems::wrong_argument_count(0, found, self.span));
        }
        let result = context.iterator_of(Type::shared(self.side.item(&map)));
        context.type_synthetic_call(SyntheticCall {
            signature: SyntheticSignature {
                template: self.side.template(),
                parameters: vec![Type::shared(map.ty().clone())],
                result,
            },
            value,
            arguments: self.arguments,
            span: self.span,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::MapIteration;
    use crate::types::forms::collection_fixtures::CollectionFixtures;
    use crate::types::forms::form_fixtures::FormFixtures;
    use crate::types::forms::iteration_fixture::{IterationCall, IterationFixture};
    use crate::types::synthetic_template::SyntheticTemplate;
    use crate::types::ty::Type;

    #[test]
    fn a_map_iteration_with_an_argument_is_refused() {
        let arguments = IterationFixture::arguments(1);
        let mut fixture = IterationFixture::default();
        let iteration = MapIteration::keys(&arguments, FormFixtures::span());
        assert!(fixture.iterate_map(iteration).is_err());
        assert_eq!(fixture.call(), None);
    }

    #[test]
    fn keys_yield_borrowed_keys_through_the_keys_template() {
        let arguments = IterationFixture::arguments(0);
        let mut fixture = IterationFixture::default();
        let _ = fixture.iterate_map(MapIteration::keys(&arguments, FormFixtures::span()));
        let expected = IterationCall {
            template: SyntheticTemplate::KEYS.text().to_string(),
            parameters: vec![Type::shared(CollectionFixtures::map())],
            result: IterationFixture::iterator_of(Type::shared(CollectionFixtures::key())),
        };
        assert_eq!(fixture.call(), Some(&expected));
    }

    #[test]
    fn values_yield_borrowed_values() {
        let arguments = IterationFixture::arguments(0);
        let mut fixture = IterationFixture::default();
        let _ = fixture.iterate_map(MapIteration::values(&arguments, FormFixtures::span()));
        let expected = IterationFixture::iterator_of(Type::shared(Type::bool()));
        assert_eq!(fixture.call().map(|call| &call.result), Some(&expected));
    }
}
