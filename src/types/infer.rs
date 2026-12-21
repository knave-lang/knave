mod argument_list_capabilities;
mod box_coercion;
mod callee_functions;
mod closure_capabilities;
mod field_capabilities;
mod form_capabilities;
mod function_value_capabilities;
mod iteration_capabilities;
mod map_key_capabilities;
mod match_capabilities;
mod open_write_capabilities;
mod passing_capabilities;
mod struct_capabilities;
mod try_capabilities;
mod variant_site_capabilities;

use super::forms::{
    Application, Association, Borrowing, ClosureLiteral, CollectionIteration, Conditional,
    Dereference, ExpectedFunction, ExpressionForm, FieldAccess, IfOperands, InlineRust,
    LabeledVariantConstruction, LiteralValue, MapIteration, MapKeyRules, MapLookup, MapUpdate,
    MapWrite, OpenSetAt, PairPartRead, PatternMatch, Propagation, Recurrence, Sequence, SliceGet,
    StringPush, StructConstruction, StructUpdate, TypeTextRequest, VariableReference,
    VariantConstruction, VectorPush, VectorWrite, WholePlaceWrite, WriteCollection,
};
use rustc_hash::FxHashMap;

use super::checker::TypeChecker;
use super::collection::Collection;
use super::expectation::Expectation;
use super::inferred_span::InferredSpan;
use super::pending::DecidedBorrows;
use super::positional_read::PositionalRead;
use super::problems::{MismatchContext, TypeProblems};
use super::ty::Type;
use super::typed::{Borrow, TypedExpr};
use crate::core::{
    BindingId, Control, Expr, ExprKind, KeyedPath, Leaf, MapOperation, Push, StructExpr,
};
use crate::diagnostic::Diagnostic;
use crate::source::Span;

impl TypeChecker {
    fn infer(&mut self, expr: &Expr) -> Result<TypedExpr, Diagnostic> {
        self.checking.inferred_expressions += 1;
        let span = expr.span();
        InferredSpan::around(self, span, |checker| match expr.kind() {
            ExprKind::Leaf(leaf) => checker.infer_leaf(leaf, span),
            ExprKind::Fn(lambda) => {
                ClosureLiteral::new(lambda, span, None).type_against(checker, None)
            }
            ExprKind::Call(callee, arguments) => {
                Application::new(callee, arguments, span).type_against(checker, None)
            }
            ExprKind::Control(control) => checker.infer_control(control, span),
            other => checker.infer_nested(other, span),
        })
    }

    fn infer_nested(&mut self, kind: &ExprKind, span: Span) -> Result<TypedExpr, Diagnostic> {
        match kind {
            ExprKind::Recur(arguments) => Recurrence::new(arguments, span).type_against(self, None),
            ExprKind::Try(value) => Propagation::new(value, span).type_against(self, None),
            ExprKind::Infer(operand) => {
                TypeTextRequest::new(operand, span).type_against(self, None)
            }
            ExprKind::Borrow(kind, value) => {
                Borrowing::new(*kind, value, span).type_against(self, None)
            }
            ExprKind::Deref(value) => Dereference::new(value, span).type_against(self, None),
            _ => self.infer_composite(kind, span),
        }
    }

    fn infer_composite(&mut self, kind: &ExprKind, span: Span) -> Result<TypedExpr, Diagnostic> {
        match kind {
            ExprKind::Struct(StructExpr::New(binding, fields)) => {
                StructConstruction::new(*binding, fields, span).type_against(self, None)
            }
            ExprKind::Struct(StructExpr::Update(base, fields)) => {
                StructUpdate::new(base, fields, span).type_against(self, None)
            }
            ExprKind::Struct(StructExpr::Field(value, label)) => {
                FieldAccess::new(value, label, span).type_against(self, None)
            }
            ExprKind::Variant(binding, arguments) => {
                VariantConstruction::new(*binding, arguments, span).type_against(self, None)
            }
            ExprKind::LabeledVariant(binding, fields) => {
                LabeledVariantConstruction::new(*binding, fields, span).type_against(self, None)
            }
            _ => self.infer_collection_form(kind, span),
        }
    }

    fn infer_collection_form(
        &mut self,
        kind: &ExprKind,
        span: Span,
    ) -> Result<TypedExpr, Diagnostic> {
        match kind {
            ExprKind::Assoc(path) => Association::new(path, span).type_against(self, None),
            ExprKind::MapAt(operation, value, arguments) => {
                self.infer_map_at(*operation, value, arguments, span)
            }
            ExprKind::PushAt(push) => self.infer_push(push, span),
            ExprKind::SetAt(path) => self.infer_set_at(path, span),
            _ => unreachable!("the caller matches a nested expression"),
        }
    }

    fn infer_leaf(&mut self, leaf: &Leaf, span: Span) -> Result<TypedExpr, Diagnostic> {
        match leaf {
            Leaf::Literal(literal) => LiteralValue::new(literal, span).type_against(self, None),
            Leaf::Var(binding) => VariableReference::new(*binding, span).type_against(self, None),
            Leaf::Quote(_) => Err(TypeProblems::quote_at_runtime(span)),
            Leaf::Rust(template) => InlineRust::new(template, span).type_against(self, None),
        }
    }

    fn infer_control(&mut self, control: &Control, span: Span) -> Result<TypedExpr, Diagnostic> {
        match control {
            Control::Block(block) => Sequence::new(block, span).type_against(self, None),
            Control::If(test, then, otherwise) => {
                let operands = IfOperands {
                    test,
                    then,
                    otherwise,
                };
                Conditional::new(operands, span).type_against(self, None)
            }
            Control::Match(value, arms) => {
                PatternMatch::new(value, arms, span).type_against(self, None)
            }
        }
    }

    pub(super) fn global_type(&mut self, binding: BindingId) -> Type {
        if let Some(current) = self.component.get(&binding) {
            return current.clone();
        }
        match self.schemes.get(&binding).cloned() {
            Some(scheme) => self.instantiation().instantiate(&scheme),
            None => {
                assert!(
                    !self.outcomes.is_unreached(binding),
                    "the definition graph missed a reference to the prelude's `{}`",
                    self.bindings.get(binding).name()
                );
                self.unifier.fresh()
            }
        }
    }

    pub(super) fn infer_against(
        &mut self,
        expr: &Expr,
        expected: &Type,
        context: MismatchContext,
    ) -> Result<TypedExpr, Diagnostic> {
        let value = self.infer_expecting(expr, expected, &context)?;
        let value = self.expected_borrow().fit(value, expected);
        self.unification()
            .expect(Expectation::new(expected, context), &value.ty, value.span)?;
        Ok(value)
    }

    fn infer_expecting(
        &mut self,
        expr: &Expr,
        expected: &Type,
        context: &MismatchContext,
    ) -> Result<TypedExpr, Diagnostic> {
        let shape = self.unifier.shallow(expected);
        InferredSpan::around(self, expr.span(), |checker| match (expr.kind(), shape) {
            (ExprKind::Fn(lambda), Type::Function(_, parameters, result))
                if parameters.len() == lambda.params.len() =>
            {
                let expectation = ExpectedFunction {
                    parameters: &parameters,
                    result: &result,
                    context: context.clone(),
                    written: matches!(context, MismatchContext::Signature { .. }),
                };
                ClosureLiteral::new(lambda, expr.span(), Some(expectation))
                    .type_against(checker, None)
            }
            (ExprKind::Call(callee, arguments), _) => {
                Application::new(callee, arguments, expr.span())
                    .type_against(checker, Some(Expectation::plain(expected)))
            }
            (ExprKind::Control(Control::Match(value, arms)), _) => {
                PatternMatch::new(value, arms, expr.span())
                    .type_against(checker, Some(Expectation::plain(expected)))
            }
            (ExprKind::Variant(binding, arguments), _) => {
                VariantConstruction::new(*binding, arguments, expr.span())
                    .type_against(checker, Some(Expectation::plain(expected)))
            }
            (ExprKind::LabeledVariant(binding, fields), _) => {
                LabeledVariantConstruction::new(*binding, fields, expr.span())
                    .type_against(checker, Some(Expectation::plain(expected)))
            }
            _ => checker.infer(expr),
        })
    }

    pub(super) fn decide_pending_passings(&mut self) -> DecidedBorrows {
        let receiver_problems = self.argument_passing().written_receiver().decide_pending();
        for problem in receiver_problems {
            self.diagnostics.push(problem);
        }
        let pending = std::mem::take(&mut self.deferred.borrows);
        let mut decided = FxHashMap::default();
        for (id, pending) in pending.iter().enumerate() {
            let decision = self.argument_passing().decide(pending);
            let borrow = decision.unwrap_or_else(|diagnostic| {
                self.diagnostics.push(diagnostic);
                Borrow::None
            });
            decided.insert(id, borrow);
        }
        DecidedBorrows::new(decided)
    }

    fn infer_map_at(
        &mut self,
        operation: MapOperation,
        value: &Expr,
        arguments: &[Expr],
        span: Span,
    ) -> Result<TypedExpr, Diagnostic> {
        let value = self.infer(value)?;
        match operation {
            MapOperation::Iter => CollectionIteration::new(arguments, span).type_with(self, value),
            MapOperation::Get => self.infer_get(value, arguments, span),
            MapOperation::First => {
                PairPartRead::new(PositionalRead::first(span), arguments).type_with(self, value)
            }
            MapOperation::Second => {
                PairPartRead::new(PositionalRead::second(span), arguments).type_with(self, value)
            }
            _ => self.infer_map_only(operation, value, arguments, span),
        }
    }

    fn infer_map_only(
        &mut self,
        operation: MapOperation,
        value: TypedExpr,
        arguments: &[Expr],
        span: Span,
    ) -> Result<TypedExpr, Diagnostic> {
        let mut rules = MapKeyRules::new(self);
        let collection = rules.map_collection(&value)?;
        rules.check_map_key(&collection, value.span);
        match operation {
            MapOperation::Update => {
                MapUpdate::new(arguments, span).type_with(self, value, collection)
            }
            MapOperation::Keys => {
                MapIteration::keys(arguments, span).type_with(self, value, collection)
            }
            _ => MapIteration::values(arguments, span).type_with(self, value, collection),
        }
    }

    fn infer_get(
        &mut self,
        value: TypedExpr,
        arguments: &[Expr],
        span: Span,
    ) -> Result<TypedExpr, Diagnostic> {
        let resolved = self.unifier.resolve(&value.ty);
        match Collection::of_referent(&resolved, &self.declarations.types().rust_types)
            .filter(Collection::is_map)
        {
            Some(map) => MapLookup::new(arguments, span).type_with(self, value, map),
            None => SliceGet::new(arguments, span).type_with(self, value),
        }
    }

    fn infer_push(&mut self, push: &Push, span: Span) -> Result<TypedExpr, Diagnostic> {
        let Push { target, item } = push;
        let value = self.infer(target)?;
        if StringPush::targets(self, &value.ty) {
            let item = self.infer(item)?;
            return StringPush::new(span).type_with(self, value, item);
        }
        VectorPush::new(item, span).type_with(self, value)
    }

    fn infer_set_at(&mut self, path: &KeyedPath, span: Span) -> Result<TypedExpr, Diagnostic> {
        let value = self.infer(&path.value)?;
        if path.names_the_whole_place() {
            return WholePlaceWrite::new(path, span).type_with(self, value);
        }
        if OpenSetAt::targets(self, path, &value) {
            return OpenSetAt::new(path, span).type_with(self, value);
        }
        let collection = WriteCollection::new(&value, path.keys.len()).resolve(self)?;
        if collection.is_map() {
            return MapWrite::new(path, span).type_with(self, value, collection);
        }
        VectorWrite::new(path, span).type_with(self, value, collection)
    }

    fn point_struct_base_to_fields(&self, error: Diagnostic, base: &Type) -> Diagnostic {
        if self.is_struct_type(base) {
            error.with_help(TypeProblems::struct_base_help())
        } else {
            error
        }
    }

    fn is_struct_type(&self, ty: &Type) -> bool {
        let declared = self.declared_types();
        matches!(self.unifier.shallow(ty), Type::Named(binding, _) if declared.is_struct(binding))
    }

    fn moved_field_base(&mut self, base: TypedExpr) -> TypedExpr {
        if self.reads_owned_field(&base) {
            TypedExpr {
                ty: self.place_types().moved(&base, &self.copy_rules()),
                ..base
            }
        } else {
            base
        }
    }

    fn reads_owned_field(&self, base: &TypedExpr) -> bool {
        base.field_place().is_some_and(|place| {
            place.reads_field()
                && !matches!(
                    self.unifier.shallow(place.root_type),
                    Type::Ref(..) | Type::Mut(..)
                )
        })
    }

    fn fresh_arguments(&mut self, binding: BindingId) -> Vec<Type> {
        (self.collected.type_arities).fresh_arguments(binding, &mut self.unifier)
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use rustc_hash::FxHashSet;

    use super::TypeChecker;
    use crate::core::{BindingArena, BindingInfo, BindingKind, ModuleId};
    use crate::source::{SourceId, Span};
    use crate::types::Type;
    use crate::types::definition_outcomes::DefinitionOutcomes;
    use crate::types::forms::{ExpressionForm, VariableReference};

    struct PlaceTypeFixture {
        checker: TypeChecker,
        span: Span,
    }

    impl PlaceTypeFixture {
        fn new() -> Self {
            Self {
                checker: TypeChecker::new::<crate::types::DroppedInlineSchemes>(
                    BindingArena::default(),
                ),
                span: Span::new(SourceId::new(0), 0..0),
            }
        }

        fn global_without_a_scheme(&mut self) -> Type {
            let binding = self.checker.bindings.add(BindingInfo::new(
                "missing".into(),
                BindingKind::Global(ModuleId::new(0)),
                None,
            ));
            self.checker.global_type(binding)
        }

        fn type_of_an_unreached_prelude_definition(&mut self) -> Type {
            let binding = self.checker.bindings.add(BindingInfo::new(
                "missed".into(),
                BindingKind::Global(ModuleId::new(0)),
                None,
            ));
            self.checker.outcomes =
                DefinitionOutcomes::new(Rc::new(FxHashSet::from_iter([binding])));
            self.checker.global_type(binding)
        }

        fn rejects_a_compile_time_only_global(&mut self) -> bool {
            let binding = self.checker.bindings.add(BindingInfo::new(
                "hidden".into(),
                BindingKind::Global(ModuleId::new(0)),
                None,
            ));
            self.checker.unchecked.insert(binding);
            VariableReference::new(binding, self.span)
                .type_against(&mut self.checker, None)
                .is_err()
        }
    }

    #[test]
    fn a_global_without_a_scheme_gets_a_fresh_type() {
        let mut fixture = PlaceTypeFixture::new();
        assert!(matches!(fixture.global_without_a_scheme(), Type::Var(_)));
    }

    #[test]
    #[should_panic(expected = "the definition graph missed a reference")]
    fn a_reference_to_an_unreached_prelude_definition_panics() {
        PlaceTypeFixture::new().type_of_an_unreached_prelude_definition();
    }

    #[test]
    fn a_compile_time_only_global_is_rejected() {
        let mut fixture = PlaceTypeFixture::new();
        assert!(fixture.rejects_a_compile_time_only_global());
    }
}
