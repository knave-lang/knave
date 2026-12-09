use super::collection_fixtures::CollectionFixtures;
use super::form_fixtures::FormFixtures;
use super::{
    CollectionItems, CollectionLookups, IteratorShapes, LiteralChecks, MapKeys, SliceShapes,
    SyntheticCalls, TypeDisplays, UnknownResolution, Unknowns,
};
use super::{CollectionIteration, MapIteration, SliceIteration};
use crate::core::{Expr, Literal};
use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::collection::Collection;
use crate::types::collection_item::CollectionItem;
use crate::types::synthetic_call::SyntheticCall;
use crate::types::synthetic_signature::SyntheticSignature;
use crate::types::ty::{Type, TypeVar};
use crate::types::typed::TypedExpr;

#[derive(Default)]
pub(in crate::types) struct IterationFixture {
    collections: CollectionFixtures,
    collection: Option<Type>,
    literal: bool,
    required_keys: usize,
    calls: Vec<IterationCall>,
}

#[derive(Debug, PartialEq)]
pub(in crate::types) struct IterationCall {
    pub(in crate::types) template: String,
    pub(in crate::types) parameters: Vec<Type>,
    pub(in crate::types) result: Type,
}

impl IterationFixture {
    pub(in crate::types) fn of(collection: Type) -> Self {
        Self {
            collection: Some(collection),
            ..Default::default()
        }
    }

    pub(in crate::types) fn literal() -> Self {
        Self {
            literal: true,
            ..Default::default()
        }
    }

    pub(in crate::types) fn iterate(&mut self, arguments: usize) -> Result<TypedExpr, Diagnostic> {
        let arguments = Self::arguments(arguments);
        let value = self.value();
        CollectionIteration::new(&arguments, FormFixtures::span()).type_with(self, value)
    }

    pub(in crate::types) fn iterate_slice(&mut self) -> Result<TypedExpr, Diagnostic> {
        let value = self.value();
        SliceIteration::new(FormFixtures::span()).type_with(self, value)
    }

    pub(in crate::types) fn iterate_map(
        &mut self,
        iteration: MapIteration<'_>,
    ) -> Result<TypedExpr, Diagnostic> {
        let map = self.collections.collection(&CollectionFixtures::map());
        let value = self.value();
        iteration.type_with(self, value, map)
    }

    pub(in crate::types) fn parameters(&self) -> Option<&Vec<Type>> {
        self.call().map(|call| &call.parameters)
    }

    fn value(&self) -> TypedExpr {
        FormFixtures::typed_leaf(Literal::Bool(true), Self::value_type())
    }

    pub(in crate::types) fn arguments(count: usize) -> Vec<Expr> {
        (0..count)
            .map(|_| FormFixtures::leaf(Literal::Bool(true)))
            .collect()
    }

    pub(in crate::types) fn item() -> Type {
        Type::shared(Type::bool())
    }

    pub(in crate::types) fn iterator_of(item: Type) -> Type {
        CollectionFixtures::vector_of(item)
    }

    pub(in crate::types) fn borrowed_slice() -> Vec<Type> {
        vec![Type::shared(CollectionFixtures::slice_of(
            CollectionFixtures::element(),
        ))]
    }

    pub(in crate::types) fn call(&self) -> Option<&IterationCall> {
        match self.calls.as_slice() {
            [call] => Some(call),
            _ => None,
        }
    }

    pub(in crate::types) fn required_keys(&self) -> usize {
        self.required_keys
    }

    fn value_type() -> Type {
        Type::Var(TypeVar::new(0))
    }
}

impl Unknowns for IterationFixture {
    fn fresh(&mut self) -> Type {
        CollectionFixtures::element()
    }
}

impl UnknownResolution for IterationFixture {
    fn resolve(&self, value: &Type) -> Type {
        value.clone()
    }
}

impl LiteralChecks for IterationFixture {
    fn is_literal(&self, _value: &Type) -> bool {
        self.literal
    }
}

impl CollectionLookups for IterationFixture {
    fn collection_of(&self, ty: &Type) -> Option<Collection> {
        self.collections.collection_of(ty)
    }
}

impl CollectionItems for IterationFixture {
    fn resolved_collection_item(&self, ty: &Type) -> Option<CollectionItem> {
        let collection = self
            .collection
            .clone()
            .filter(|_| *ty == Self::value_type())?;
        Some(CollectionItem {
            item: Self::item(),
            collection,
        })
    }
}

impl IteratorShapes for IterationFixture {
    fn iterator_of(&self, item: Type) -> Type {
        Self::iterator_of(item)
    }
}

impl SliceShapes for IterationFixture {
    fn slice_of(&self, element: Type) -> Type {
        CollectionFixtures::slice_of(element)
    }
}

impl MapKeys for IterationFixture {
    fn require_map_key(&mut self, _map: &Collection, _span: Span) {
        self.required_keys += 1;
    }
}

impl TypeDisplays for IterationFixture {
    fn describe(&mut self, _ty: &Type) -> String {
        "described".to_string()
    }
}

impl SyntheticCalls for IterationFixture {
    fn type_synthetic_call(&mut self, call: SyntheticCall<'_>) -> Result<TypedExpr, Diagnostic> {
        let SyntheticSignature {
            template,
            parameters,
            result,
        } = call.signature;
        let template = template.to_string();
        self.calls.push(IterationCall {
            template,
            parameters,
            result,
        });
        Ok(call.value)
    }
}
