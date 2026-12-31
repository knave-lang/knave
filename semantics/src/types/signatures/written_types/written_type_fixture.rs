use rustc_hash::FxHashMap;

use super::written_type_variables::WrittenTypeVariables;
use crate::core::{
    BindingArena, BindingId, BindingInfo, BindingKind, ClosureKind, FieldLabel, FieldSpelling,
    ModuleId, PrimitiveType, ReferenceKind, RustTraitDeclaration, TypeBinder, TypeBound, TypeExpr,
    TypeExprKind, VariantDeclaration, VariantPayload, WritingModule,
};
use crate::diagnostic::Diagnostic;
use crate::source::{SourceId, Span};
use crate::types::RustTrait;
use crate::types::checker::TypeChecker;
use crate::types::declarations::{
    CollectedEnum, CollectedRustTrait, CollectedStruct, DeclaredGenerics,
};
use crate::types::projection::ProjectionTable;
use crate::types::traits::TraitFixture;
use crate::types::ty::{Bound, GenericId, Type};

pub(in crate::types) struct WrittenTypeFixture {
    pub(in crate::types) checker: TypeChecker,
}

impl WrittenTypeFixture {
    pub(in crate::types) fn new() -> Self {
        Self {
            checker: TypeChecker::new::<crate::types::DroppedInlineSchemes>(BindingArena::default()),
        }
    }

    pub(in crate::types) fn span() -> Span {
        Span::new(SourceId::new(0), 0..0)
    }

    pub(in crate::types) fn type_variable(&mut self, name: &str) -> BindingId {
        self.binding(name, BindingKind::TypeVariable)
    }

    pub(in crate::types) fn associated_type(&mut self, name: &str) -> BindingId {
        self.binding(name, BindingKind::AssociatedType)
    }

    pub(in crate::types) fn lifetime(&mut self, name: &str) -> BindingId {
        self.binding(name, BindingKind::Lifetime)
    }

    pub(in crate::types) fn declared_struct(&mut self, name: &str, arity: usize) -> BindingId {
        let binding = self.binding(name, BindingKind::Struct(ModuleId::new(0)));
        (self.checker.collected.type_arities).extend([(binding, arity)]);
        binding
    }

    pub(in crate::types) fn named_trait(&mut self, name: &str) -> BindingId {
        self.binding(name, BindingKind::Trait(ModuleId::new(0)))
    }

    pub(in crate::types) fn binding(&mut self, name: &str, kind: BindingKind) -> BindingId {
        self.checker
            .bindings
            .add(BindingInfo::new(name.into(), kind, None))
    }

    pub(in crate::types) fn expression(kind: TypeExprKind) -> TypeExpr {
        TypeExpr::new(kind, Self::span())
    }

    pub(in crate::types) fn integer() -> TypeExpr {
        Self::expression(TypeExprKind::Primitive(PrimitiveType::I64))
    }

    pub(in crate::types) fn named(binding: BindingId, arguments: Vec<TypeExpr>) -> TypeExpr {
        Self::expression(TypeExprKind::Named(binding, arguments))
    }

    pub(in crate::types) fn reference(kind: ReferenceKind, inner: TypeExpr) -> TypeExpr {
        Self::expression(TypeExprKind::Reference(kind, None, Box::new(inner)))
    }

    pub(in crate::types) fn function(parameters: Vec<TypeExpr>, result: TypeExpr) -> TypeExpr {
        Self::expression(TypeExprKind::Function(
            ClosureKind::Fn,
            parameters,
            Box::new(result),
        ))
    }

    pub(in crate::types) fn bounded(variable: BindingId, bounds: &[BindingId]) -> TypeBinder {
        TypeBinder {
            variable,
            bounds: bounds
                .iter()
                .map(|binding| TypeBound::new(*binding, None))
                .collect(),
            span: Self::span(),
            lifetime: false,
        }
    }

    pub(in crate::types) fn lifetime_binder(variable: BindingId) -> TypeBinder {
        TypeBinder {
            variable,
            bounds: Vec::new(),
            span: Self::span(),
            lifetime: true,
        }
    }

    pub(in crate::types) fn lower(
        &mut self,
        type_expr: &TypeExpr,
        scope: &FxHashMap<BindingId, GenericId>,
    ) -> Result<Type, Diagnostic> {
        self.checker.written_types().lower_type(type_expr, scope)
    }

    pub(in crate::types) fn lower_without_generics(
        &mut self,
        type_expr: &TypeExpr,
    ) -> Result<Type, Diagnostic> {
        self.checker
            .written_types()
            .lower_without_generics(type_expr)
    }

    pub(in crate::types) fn lower_bound(&mut self, bound: &TypeBound) -> Result<Bound, Diagnostic> {
        self.checker
            .written_types()
            .lower_type_bound(bound, &FxHashMap::default())
    }

    pub(in crate::types) fn bound_with_argument(binding: BindingId) -> TypeBound {
        TypeBound::new(binding, Some(Self::integer()))
    }

    pub(in crate::types) fn holding_trait(
        &mut self,
        rust_trait: impl FnOnce(&RustTraitDeclaration) -> RustTrait,
    ) -> BindingId {
        let binding = self.named_trait("shown");
        let declaration = TraitFixture::declaration(binding, Vec::new());
        let rust_trait = rust_trait(&declaration);
        let collected =
            CollectedRustTrait::new(&declaration, rust_trait, &ProjectionTable::default());
        let traits = self.checker.declarations.open_builder().traits();
        traits.enter_rust_trait(collected, &mut self.checker.collected.synthetic_bindings);
        binding
    }

    pub(in crate::types) fn field_label(name: &str) -> FieldLabel {
        FieldLabel {
            name: name.into(),
            span: Self::span(),
            spelling: FieldSpelling::Bare,
            written_in: WritingModule::default(),
        }
    }

    pub(in crate::types) fn variant(
        &mut self,
        name: &str,
        payload: VariantPayload,
    ) -> VariantDeclaration {
        VariantDeclaration {
            binding: self.binding(name, BindingKind::Local),
            name: name.into(),
            payload,
            span: Self::span(),
        }
    }

    pub(in crate::types) fn type_variables(&self, type_expr: &TypeExpr) -> Vec<BindingId> {
        WrittenTypeVariables::new(&self.checker.bindings).of(type_expr)
    }

    pub(in crate::types) fn enter_struct(
        &mut self,
        binding: BindingId,
        collected: CollectedStruct,
    ) {
        let types = self.checker.declarations.open_builder().types();
        types.enter_struct(binding, collected, &mut self.checker.reports.diagnostics);
    }

    pub(in crate::types) fn enter_enum(&mut self, binding: BindingId, collected: CollectedEnum) {
        let types = self.checker.declarations.open_builder().types();
        types.enter_enum(binding, collected, &mut self.checker.reports.diagnostics);
    }

    pub(in crate::types) fn declared_generics(&mut self) -> DeclaredGenerics {
        DeclaredGenerics::from(std::mem::take(&mut self.checker.generics))
    }
}
