use super::{CollectionIterationTyping, SliceIteration};
use crate::core::Expr;
use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::collection::Collection;
use crate::types::collection_item::CollectionItem;
use crate::types::collection_kind::CollectionKind;
use crate::types::problems::TypeProblems;
use crate::types::synthetic_call::SyntheticCall;
use crate::types::synthetic_signature::SyntheticSignature;
use crate::types::synthetic_template::SyntheticTemplate;
use crate::types::ty::Type;
use crate::types::typed::TypedExpr;

pub(in crate::types) struct CollectionIteration<'e> {
    arguments: &'e [Expr],
    span: Span,
}

impl<'e> CollectionIteration<'e> {
    pub(in crate::types) fn new(arguments: &'e [Expr], span: Span) -> Self {
        Self { arguments, span }
    }

    pub(in crate::types) fn type_with<C: CollectionIterationTyping>(
        &self,
        context: &mut C,
        value: TypedExpr,
    ) -> Result<TypedExpr, Diagnostic> {
        if !self.arguments.is_empty() {
            let found = self.arguments.len();
            return Err(TypeProblems::wrong_argument_count(0, found, self.span));
        }
        match Self::base(context, &value) {
            IteratedBase::Slice => SliceIteration::new(self.span).type_with(context, value),
            IteratedBase::Collection(iterated) => self.iterate_collection(context, value, iterated),
            IteratedBase::NotACollection(resolved) => Err(TypeProblems::iter_needs_collection(
                &context.describe(&resolved),
                value.span,
            )),
        }
    }

    fn base<C: CollectionIterationTyping>(context: &C, value: &TypedExpr) -> IteratedBase {
        let Some(collection_item) = context.resolved_collection_item(&value.ty) else {
            let resolved = context.resolve(&value.ty);
            if resolved.is_unknown() && !context.is_literal(&resolved) {
                return IteratedBase::Slice;
            }
            return IteratedBase::NotACollection(resolved);
        };
        let classified = context.collection_of(&collection_item.collection);
        if classified
            .as_ref()
            .is_some_and(|collection| collection.kind() == CollectionKind::Vector)
        {
            return IteratedBase::Slice;
        }
        IteratedBase::Collection(IteratedCollection {
            collection_item,
            classified,
        })
    }

    fn iterate_collection<C: CollectionIterationTyping>(
        &self,
        context: &mut C,
        value: TypedExpr,
        iterated: IteratedCollection,
    ) -> Result<TypedExpr, Diagnostic> {
        let IteratedCollection {
            collection_item,
            classified,
        } = iterated;
        if let Some(map) = classified.filter(Collection::is_map) {
            context.require_map_key(&map, value.span);
        }
        let result = context.iterator_of(collection_item.item);
        context.type_synthetic_call(SyntheticCall {
            signature: SyntheticSignature {
                template: SyntheticTemplate::ITERATE.text(),
                parameters: vec![Type::shared(collection_item.collection)],
                result,
            },
            value,
            arguments: self.arguments,
            span: self.span,
        })
    }
}

enum IteratedBase {
    Slice,
    Collection(IteratedCollection),
    NotACollection(Type),
}

struct IteratedCollection {
    collection_item: CollectionItem,
    classified: Option<Collection>,
}

#[cfg(test)]
mod tests {
    use crate::types::forms::collection_fixtures::CollectionFixtures;
    use crate::types::forms::form_fixtures::FormFixtures;
    use crate::types::forms::iteration_fixture::IterationFixture;
    use crate::types::problems::TypeProblems;
    use crate::types::ty::Type;

    #[test]
    fn an_iteration_with_an_argument_is_refused() {
        let mut fixture = IterationFixture::of(CollectionFixtures::map());
        assert!(fixture.iterate(1).is_err());
        assert_eq!(fixture.call(), None);
    }

    #[test]
    fn an_unknown_base_iterates_as_a_slice() {
        let mut fixture = IterationFixture::default();
        let _ = fixture.iterate(0);
        assert_eq!(
            fixture.parameters(),
            Some(&IterationFixture::borrowed_slice())
        );
    }

    #[test]
    fn a_literal_base_is_refused_as_no_collection() {
        let mut fixture = IterationFixture::literal();
        let refusal = fixture.iterate(0).err().map(|error| format!("{error:?}"));
        let expected = TypeProblems::iter_needs_collection("described", FormFixtures::span());
        assert_eq!(refusal, Some(format!("{expected:?}")));
    }

    #[test]
    fn a_vector_iterates_as_a_slice() {
        let mut fixture = IterationFixture::of(CollectionFixtures::vector_of(Type::bool()));
        let _ = fixture.iterate(0);
        assert_eq!(
            fixture.parameters(),
            Some(&IterationFixture::borrowed_slice())
        );
    }

    #[test]
    fn a_map_iteration_requires_its_key_bounds() {
        let mut fixture = IterationFixture::of(CollectionFixtures::map());
        let _ = fixture.iterate(0);
        assert_eq!(fixture.required_keys(), 1);
    }

    #[test]
    fn a_map_iteration_borrows_the_map() {
        let mut fixture = IterationFixture::of(CollectionFixtures::map());
        let _ = fixture.iterate(0);
        let expected = vec![Type::shared(CollectionFixtures::map())];
        assert_eq!(fixture.parameters(), Some(&expected));
    }

    #[test]
    fn an_unclassified_collection_is_iterated_through_a_borrow_without_key_bounds() {
        let slice = CollectionFixtures::slice_of(Type::bool());
        let mut fixture = IterationFixture::of(slice.clone());
        let _ = fixture.iterate(0);
        assert_eq!(fixture.parameters(), Some(&vec![Type::shared(slice)]));
        assert_eq!(fixture.required_keys(), 0);
    }

    #[test]
    fn a_map_iteration_yields_the_collection_item() {
        let mut fixture = IterationFixture::of(CollectionFixtures::map());
        let _ = fixture.iterate(0);
        let expected = IterationFixture::iterator_of(IterationFixture::item());
        assert_eq!(fixture.call().map(|call| &call.result), Some(&expected));
    }
}
