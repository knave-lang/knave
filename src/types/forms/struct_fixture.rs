use std::rc::Rc;

use crate::core::{
    BindingArena, BindingId, BindingKind, Expr, FieldLabel, FieldSpelling, Literal, ReferenceKind,
    WritingModule,
};
use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::declarations::Declarations;
use crate::types::expectation::Expectation;
use crate::types::fields::{FieldRead, FieldVisibility};
use crate::types::forms::form_fixtures::FormFixtures;
use crate::types::forms::{
    Bindings, ChildTyping, DeclaredFieldReads, ExpectedChildTyping, ExpressionForm, FieldMoves,
    LiteralKinds, PastedTypes, PlainTypeDisplays, PrivateFields, StructConstruction,
    StructDeclarations, StructUpdate, TypeArguments, TypeFitting, UnknownResolution, UpdateBounds,
};
use crate::types::pasted_type::PastedType;
use crate::types::problems::{BorrowedStruct, OwnerName, PathProblems, TypeProblems};
use crate::types::ty::{GenericId, Type, TypeVar};
use crate::types::typed::TypedExpr;
use crate::types::unifier::LiteralKind;

pub(in crate::types) struct StructFixture {
    pub(in crate::types) base: Type,
    pub(in crate::types) declared: Vec<Type>,
    pub(in crate::types) literal: Option<LiteralKind>,
    pub(in crate::types) candidates: Vec<BindingId>,
    pub(in crate::types) moved: usize,
    pub(in crate::types) expected: Vec<Type>,
    pub(in crate::types) fitted: Vec<Type>,
    declarations: Declarations,
    bindings: BindingArena,
}

impl StructFixture {
    pub(in crate::types) const POINT: BindingId = BindingId::from_index(0);
    pub(in crate::types) const LINE: BindingId = BindingId::from_index(1);
    pub(in crate::types) const NAME: &str = "point";
    pub(in crate::types) const SHOWN: &str = "shown";

    pub(in crate::types) fn of(base: Type) -> Self {
        Self {
            base,
            declared: vec![Type::Generic(GenericId::new(0)), Type::unit()],
            literal: None,
            candidates: vec![Self::POINT],
            moved: 0,
            expected: Vec::new(),
            fitted: Vec::new(),
            declarations: Declarations::default(),
            bindings: BindingArena::default(),
        }
    }

    pub(in crate::types) fn new() -> Self {
        Self::of(Self::point())
    }

    pub(in crate::types) fn argument() -> Type {
        Type::bool()
    }

    pub(in crate::types) fn point() -> Type {
        Type::Named(Self::POINT, vec![Self::argument()])
    }

    pub(in crate::types) fn construct(&mut self, names: &[&str]) -> Result<TypedExpr, Diagnostic> {
        let fields = Self::fields(names);
        StructConstruction::new(Self::POINT, &fields, FormFixtures::span()).type_against(self, None)
    }

    pub(in crate::types) fn update(&mut self, names: &[&str]) -> Result<TypedExpr, Diagnostic> {
        let base = FormFixtures::leaf(Literal::Bool(true));
        let fields = Self::fields(names);
        StructUpdate::new(&base, &fields, FormFixtures::span()).type_against(self, None)
    }

    pub(in crate::types) fn label(name: &str, at: usize) -> FieldLabel {
        FieldLabel {
            name: Rc::from(name),
            span: FormFixtures::span_at(at),
            spelling: FieldSpelling::Keyword,
            written_in: WritingModule::default(),
        }
    }

    pub(in crate::types) fn refusal(refused: Result<TypedExpr, Diagnostic>) -> Option<String> {
        refused.err().map(|diagnostic| format!("{diagnostic:?}"))
    }

    pub(in crate::types) fn borrowed_base(access: ReferenceKind) -> String {
        let borrowed = BorrowedStruct {
            name: Self::SHOWN.into(),
            written: PastedType::new(Self::SHOWN.into()),
            shown: Self::SHOWN.into(),
            access,
        };
        let expected = PathProblems::borrowed_update_base(&borrowed, FormFixtures::span());
        format!("{expected:?}")
    }

    fn fields(names: &[&str]) -> Vec<(FieldLabel, Expr)> {
        (names.iter().enumerate())
            .map(|(at, name)| {
                (
                    Self::label(name, at),
                    FormFixtures::leaf_at(Literal::Bool(true), at),
                )
            })
            .collect()
    }
}

impl Bindings for StructFixture {
    fn binding_name(&self, _binding: BindingId) -> String {
        Self::NAME.to_string()
    }

    fn shown_name(&self, binding: BindingId) -> String {
        self.binding_name(binding)
    }

    fn owner_name(&self, binding: BindingId) -> OwnerName {
        OwnerName::unqualified(&self.binding_name(binding))
    }

    fn binding_kind(&self, _binding: BindingId) -> BindingKind {
        BindingKind::Local
    }
}

impl TypeArguments for StructFixture {
    fn fresh_arguments(&mut self, _owner: BindingId) -> Vec<Type> {
        vec![Self::argument()]
    }
}

impl StructDeclarations for StructFixture {
    fn instantiated_fields(&self, _binding: BindingId, arguments: &[Type]) -> Vec<(Rc<str>, Type)> {
        vec![
            (Rc::from("x"), arguments[0].clone()),
            (Rc::from("y"), Type::unit()),
        ]
    }

    fn declared_field_types(&self, _binding: BindingId) -> Vec<&Type> {
        self.declared.iter().collect()
    }

    fn is_struct(&self, binding: BindingId) -> bool {
        binding == Self::POINT
    }

    fn names_struct(&self, ty: &Type) -> bool {
        matches!(ty, Type::Named(Self::POINT, _))
    }

    fn structs_with_fields(&self, _fields: &[&FieldLabel]) -> Vec<BindingId> {
        self.candidates.clone()
    }
}

impl DeclaredFieldReads for StructFixture {
    fn declared_read(
        &self,
        _owner: BindingId,
        _field: &str,
        _arguments: &[Type],
    ) -> Option<FieldRead> {
        unreachable!("an update reads no field")
    }
}

impl ExpectedChildTyping for StructFixture {
    fn type_child_guided_by(
        &mut self,
        _child: &Expr,
        _expectation: &Expectation,
    ) -> Result<TypedExpr, Diagnostic> {
        unreachable!("a struct fits each field")
    }

    fn type_child_against(
        &mut self,
        _child: &Expr,
        expectation: Expectation,
    ) -> Result<TypedExpr, Diagnostic> {
        self.expected.push(expectation.expected.clone());
        Ok(FormFixtures::typed_leaf(
            Literal::Bool(true),
            expectation.expected.clone(),
        ))
    }
}

impl ChildTyping for StructFixture {
    fn type_child(&mut self, _child: &Expr) -> Result<TypedExpr, Diagnostic> {
        Ok(FormFixtures::typed_leaf(
            Literal::Bool(true),
            self.base.clone(),
        ))
    }
}

impl FieldMoves for StructFixture {
    fn moved_base(&mut self, base: TypedExpr) -> TypedExpr {
        self.moved += 1;
        base
    }
}

impl LiteralKinds for StructFixture {
    fn literal_kind(&self, _var: TypeVar) -> Option<LiteralKind> {
        self.literal
    }
}

impl UnknownResolution for StructFixture {
    fn resolve(&self, value: &Type) -> Type {
        value.clone()
    }
}

impl TypeFitting for StructFixture {
    fn fit(
        &mut self,
        expectation: Expectation,
        _found: &Type,
        _span: Span,
    ) -> Result<(), Diagnostic> {
        self.fitted.push(expectation.expected.clone());
        Ok(())
    }
}

impl PastedTypes for StructFixture {
    fn pasted_as_code(&self, _ty: &Type) -> PastedType {
        PastedType::new(Self::SHOWN.into())
    }
}

impl PlainTypeDisplays for StructFixture {
    fn show(&self, _ty: &Type) -> String {
        Self::SHOWN.to_string()
    }
}

impl PrivateFields for StructFixture {
    fn field_visibility(&self) -> FieldVisibility<'_> {
        FieldVisibility::new(&self.declarations, &self.bindings)
    }
}

impl UpdateBounds for StructFixture {
    fn unbound_update(&self, _owner: &Type, span: Span) -> Diagnostic {
        TypeProblems::no_fields(Self::SHOWN, span)
    }
}
