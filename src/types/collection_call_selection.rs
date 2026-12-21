use super::checker::TypeChecker;
use super::collection::Collection;
use super::forms::{
    Association, ChildTyping, CollectionIteration, ExpressionForm, MapIteration, MapKeyRules,
    MapLookup, MapUpdate, MapWrite, OpenSetAt, PairPartRead, ReferentCollections, SliceGet,
    StringPush, UnknownResolution, VectorPush, VectorWrite, WholePlaceWrite, WriteCollection,
};
use super::positional_read::PositionalRead;
use super::typed::TypedExpr;
use crate::core::{Expr, ExprKind, KeyedPath, MapOperation, Push};
use crate::diagnostic::Diagnostic;
use crate::source::Span;

pub(super) struct CollectionCallSelection<'e> {
    kind: &'e ExprKind,
    span: Span,
}

impl<'e> CollectionCallSelection<'e> {
    pub(super) fn of(expr: &'e Expr) -> Self {
        Self {
            kind: expr.kind(),
            span: expr.span(),
        }
    }

    pub(super) fn type_in(&self, checker: &mut TypeChecker) -> Result<TypedExpr, Diagnostic> {
        match self.kind {
            ExprKind::Assoc(path) => Association::new(path, self.span).type_against(checker, None),
            ExprKind::MapAt(operation, value, arguments) => {
                let value = checker.type_child(value)?;
                CollectionReadSelection {
                    operation: *operation,
                    arguments,
                    span: self.span,
                }
                .type_with(checker, value)
            }
            ExprKind::PushAt(push) => self.type_push(checker, push),
            ExprKind::SetAt(path) => self.type_write(checker, path),
            _ => unreachable!("`FormSelection` selects every other expression's form"),
        }
    }

    fn type_push(&self, checker: &mut TypeChecker, push: &Push) -> Result<TypedExpr, Diagnostic> {
        let Push { target, item } = push;
        let value = checker.type_child(target)?;
        if StringPush::targets(checker, &value.ty) {
            let item = checker.type_child(item)?;
            return StringPush::new(self.span).type_with(checker, value, item);
        }
        VectorPush::new(item, self.span).type_with(checker, value)
    }

    fn type_write(
        &self,
        checker: &mut TypeChecker,
        path: &KeyedPath,
    ) -> Result<TypedExpr, Diagnostic> {
        let value = checker.type_child(&path.value)?;
        if path.names_the_whole_place() {
            return WholePlaceWrite::new(path, self.span).type_with(checker, value);
        }
        if OpenSetAt::targets(checker, path, &value) {
            return OpenSetAt::new(path, self.span).type_with(checker, value);
        }
        let collection = WriteCollection::new(&value, path.keys.len()).resolve(checker)?;
        if collection.is_map() {
            return MapWrite::new(path, self.span).type_with(checker, value, collection);
        }
        VectorWrite::new(path, self.span).type_with(checker, value, collection)
    }
}

struct CollectionReadSelection<'e> {
    operation: MapOperation,
    arguments: &'e [Expr],
    span: Span,
}

impl CollectionReadSelection<'_> {
    fn type_with(
        &self,
        checker: &mut TypeChecker,
        value: TypedExpr,
    ) -> Result<TypedExpr, Diagnostic> {
        match self.operation {
            MapOperation::Iter => {
                CollectionIteration::new(self.arguments, self.span).type_with(checker, value)
            }
            MapOperation::Get => self.type_get(checker, value),
            MapOperation::First => {
                PairPartRead::new(PositionalRead::first(self.span), self.arguments)
                    .type_with(checker, value)
            }
            MapOperation::Second => {
                PairPartRead::new(PositionalRead::second(self.span), self.arguments)
                    .type_with(checker, value)
            }
            _ => self.type_map_read(checker, value),
        }
    }

    fn type_get(
        &self,
        checker: &mut TypeChecker,
        value: TypedExpr,
    ) -> Result<TypedExpr, Diagnostic> {
        let resolved = checker.resolve(&value.ty);
        match checker
            .collection_of_referent(&resolved)
            .filter(Collection::is_map)
        {
            Some(map) => MapLookup::new(self.arguments, self.span).type_with(checker, value, map),
            None => SliceGet::new(self.arguments, self.span).type_with(checker, value),
        }
    }

    fn type_map_read(
        &self,
        checker: &mut TypeChecker,
        value: TypedExpr,
    ) -> Result<TypedExpr, Diagnostic> {
        let mut rules = MapKeyRules::new(checker);
        let collection = rules.map_collection(&value)?;
        rules.check_map_key(&collection, value.span);
        match self.operation {
            MapOperation::Update => {
                MapUpdate::new(self.arguments, self.span).type_with(checker, value, collection)
            }
            MapOperation::Keys => {
                MapIteration::keys(self.arguments, self.span).type_with(checker, value, collection)
            }
            _ => MapIteration::values(self.arguments, self.span)
                .type_with(checker, value, collection),
        }
    }
}
