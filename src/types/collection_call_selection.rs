use super::collection::Collection;
use super::collection_call::CollectionCall;
use super::forms::{
    Association, CollectionCallTyping, CollectionIteration, ExpressionForm, MapIteration,
    MapKeyRules, MapLookup, MapUpdate, MapWrite, OpenSetAt, PairPartRead, SliceGet, StringPush,
    VectorPush, VectorWrite, WholePlaceWrite, WriteCollection,
};
use super::positional_read::PositionalRead;
use super::typed::TypedExpr;
use crate::core::{Expr, KeyedPath, MapOperation, Push};
use crate::diagnostic::Diagnostic;
use crate::source::Span;

pub(super) struct CollectionCallSelection<'e> {
    call: CollectionCall<'e>,
    span: Span,
}

impl<'e> CollectionCallSelection<'e> {
    pub(super) fn new(call: CollectionCall<'e>, span: Span) -> Self {
        Self { call, span }
    }

    pub(super) fn type_in<C: CollectionCallTyping>(
        &self,
        context: &mut C,
    ) -> Result<TypedExpr, Diagnostic> {
        match self.call {
            CollectionCall::Assoc(path) => {
                Association::new(path, self.span).type_against(context, None)
            }
            CollectionCall::MapAt(operation, value, arguments) => {
                let value = context.type_child(value)?;
                CollectionReadSelection {
                    operation,
                    arguments,
                    span: self.span,
                }
                .type_with(context, value)
            }
            CollectionCall::PushAt(push) => self.type_push(context, push),
            CollectionCall::SetAt(path) => self.type_write(context, path),
        }
    }

    fn type_push<C: CollectionCallTyping>(
        &self,
        context: &mut C,
        push: &Push,
    ) -> Result<TypedExpr, Diagnostic> {
        let Push { target, item } = push;
        let value = context.type_child(target)?;
        if StringPush::targets(context, &value.ty) {
            let item = context.type_child(item)?;
            return StringPush::new(self.span).type_with(context, value, item);
        }
        VectorPush::new(item, self.span).type_with(context, value)
    }

    fn type_write<C: CollectionCallTyping>(
        &self,
        context: &mut C,
        path: &KeyedPath,
    ) -> Result<TypedExpr, Diagnostic> {
        let value = context.type_child(&path.value)?;
        if path.names_the_whole_place() {
            return WholePlaceWrite::new(path, self.span).type_with(context, value);
        }
        if OpenSetAt::targets(context, path, &value) {
            return OpenSetAt::new(path, self.span).type_with(context, value);
        }
        let collection = WriteCollection::new(&value, path.keys.len()).resolve(context)?;
        if collection.is_map() {
            return MapWrite::new(path, self.span).type_with(context, value, collection);
        }
        VectorWrite::new(path, self.span).type_with(context, value, collection)
    }
}

struct CollectionReadSelection<'e> {
    operation: MapOperation,
    arguments: &'e [Expr],
    span: Span,
}

impl CollectionReadSelection<'_> {
    fn type_with<C: CollectionCallTyping>(
        &self,
        context: &mut C,
        value: TypedExpr,
    ) -> Result<TypedExpr, Diagnostic> {
        match self.operation {
            MapOperation::Iter => {
                CollectionIteration::new(self.arguments, self.span).type_with(context, value)
            }
            MapOperation::Get => self.type_get(context, value),
            MapOperation::First => {
                PairPartRead::new(PositionalRead::first(self.span), self.arguments)
                    .type_with(context, value)
            }
            MapOperation::Second => {
                PairPartRead::new(PositionalRead::second(self.span), self.arguments)
                    .type_with(context, value)
            }
            _ => self.type_map_read(context, value),
        }
    }

    fn type_get<C: CollectionCallTyping>(
        &self,
        context: &mut C,
        value: TypedExpr,
    ) -> Result<TypedExpr, Diagnostic> {
        let resolved = context.resolve(&value.ty);
        match context
            .collection_of_referent(&resolved)
            .filter(Collection::is_map)
        {
            Some(map) => MapLookup::new(self.arguments, self.span).type_with(context, value, map),
            None => SliceGet::new(self.arguments, self.span).type_with(context, value),
        }
    }

    fn type_map_read<C: CollectionCallTyping>(
        &self,
        context: &mut C,
        value: TypedExpr,
    ) -> Result<TypedExpr, Diagnostic> {
        let mut rules = MapKeyRules::new(context);
        let collection = rules.map_collection(&value)?;
        rules.check_map_key(&collection, value.span);
        match self.operation {
            MapOperation::Update => {
                MapUpdate::new(self.arguments, self.span).type_with(context, value, collection)
            }
            MapOperation::Keys => {
                MapIteration::keys(self.arguments, self.span).type_with(context, value, collection)
            }
            _ => MapIteration::values(self.arguments, self.span)
                .type_with(context, value, collection),
        }
    }
}
