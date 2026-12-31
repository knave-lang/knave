use super::assumed_collections::AssumedCollections;
use super::collection_assumption::CollectionAssumption;
use super::copy::InferredCopies;
use super::literal_defaults::LiteralDefaults;
use super::literal_parameters::LiteralParameters;
use super::ty::Type;
use super::typed::TypedExpr;
use super::unifier::Unifier;
use crate::core::BindingId;
use crate::source::Span;

#[derive(Default)]
pub(super) struct LiteralState {
    literal_defaults: LiteralDefaults,
    inferred_copies: InferredCopies,
    assumed_collections: AssumedCollections,
    literal_parameters: LiteralParameters,
}

impl LiteralState {
    pub(super) fn new(
        literal_defaults: LiteralDefaults,
        inferred_copies: InferredCopies,
        literal_parameters: LiteralParameters,
    ) -> Self {
        Self {
            literal_defaults,
            inferred_copies,
            assumed_collections: AssumedCollections::default(),
            literal_parameters,
        }
    }

    pub(super) fn literal_defaults(&self) -> &LiteralDefaults {
        &self.literal_defaults
    }

    pub(super) fn assumed_collection(
        &self,
        function: BindingId,
        position: usize,
    ) -> Option<CollectionAssumption> {
        self.assumed_collections.get(function, position)
    }

    pub(super) fn assumed_collections_mut(&mut self) -> &mut AssumedCollections {
        &mut self.assumed_collections
    }

    pub(super) fn assume_unknown_collection(
        &mut self,
        target: &TypedExpr,
        assumption: CollectionAssumption,
        unifier: &Unifier,
    ) {
        let referent = unifier
            .substitution()
            .resolve(&target.ty)
            .referent()
            .clone();
        if matches!(referent, Type::Var(_)) {
            self.assumed_collections.assume(target, assumption);
        }
    }

    pub(super) fn copied_again_at(&self, binding: BindingId) -> Option<Span> {
        self.inferred_copies.copied_again_at(binding)
    }

    pub(super) fn literal_parameters(&self) -> LiteralParameters {
        self.literal_parameters
    }
}

#[cfg(test)]
mod tests {
    use super::LiteralState;
    use crate::core::{BindingId, ExprKind, ReferenceKind};
    use crate::source::{SourceId, Span};
    use crate::typed_fixtures::TypedSource;
    use crate::types::collection_assumption::CollectionAssumption;
    use crate::types::graph::DefinitionGraph;
    use crate::types::ty::Type;
    use crate::types::typed::{TypedExpr, TypedExprKind, TypedLeaf};
    use crate::types::unifier::Unifier;

    const ITEMS_POSITION: usize = 0;

    struct AssumptionFixture {
        literals: LiteralState,
        unifier: Unifier,
        function: BindingId,
        items: BindingId,
    }

    impl AssumptionFixture {
        fn recorded() -> Self {
            let source = TypedSource::expand("(defn first-of (items) items)\n");
            let graph = DefinitionGraph::of(source.program());
            let mut literals = LiteralState::default();
            let mut taking_items = None;
            for definition in graph.definitions() {
                literals
                    .assumed_collections_mut()
                    .record_parameters(definition.binding, definition.value);
                if let ExprKind::Fn(lambda) = definition.value.kind()
                    && source.program().bindings.get(definition.binding).name() == "first-of"
                {
                    taking_items = Some((definition.binding, lambda.params[0].binding));
                }
            }
            let (function, items) = taking_items.expect("the program defines first-of");
            Self {
                literals,
                unifier: Unifier::default(),
                function,
                items,
            }
        }

        fn assume_push_target(&mut self, target: &TypedExpr) {
            let assumption = CollectionAssumption::PushTarget;
            (self.literals).assume_unknown_collection(target, assumption, &self.unifier);
        }

        fn assumed_items(&self) -> Option<CollectionAssumption> {
            self.literals
                .assumed_collection(self.function, ITEMS_POSITION)
        }

        fn open_items(&mut self) -> TypedExpr {
            let open = self.unifier.variables().fresh();
            self.items_of(open)
        }

        fn items_of(&self, ty: Type) -> TypedExpr {
            Self::expression(TypedExprKind::Leaf(TypedLeaf::Local(self.items)), ty)
        }

        fn borrowed(place: TypedExpr) -> TypedExpr {
            let ty = Type::mutable(place.ty.clone());
            Self::expression(
                TypedExprKind::Borrow(ReferenceKind::Mutable, Box::new(place)),
                ty,
            )
        }

        fn expression(kind: TypedExprKind, ty: Type) -> TypedExpr {
            TypedExpr {
                kind,
                ty,
                span: Span::new(SourceId::new(0), 0..1),
            }
        }
    }

    #[test]
    fn a_parameter_of_unknown_type_is_assumed_a_collection() {
        let mut fixture = AssumptionFixture::recorded();
        let items = fixture.open_items();
        fixture.assume_push_target(&items);
        assert_eq!(
            fixture.assumed_items(),
            Some(CollectionAssumption::PushTarget)
        );
    }

    #[test]
    fn a_borrowed_parameter_of_unknown_type_is_assumed_a_collection() {
        let mut fixture = AssumptionFixture::recorded();
        let items = AssumptionFixture::borrowed(fixture.open_items());
        fixture.assume_push_target(&items);
        assert_eq!(
            fixture.assumed_items(),
            Some(CollectionAssumption::PushTarget)
        );
    }

    #[test]
    fn a_parameter_of_known_type_is_assumed_nothing() {
        let mut fixture = AssumptionFixture::recorded();
        let items = fixture.items_of(Type::unit());
        fixture.assume_push_target(&items);
        assert_eq!(fixture.assumed_items(), None);
    }
}
