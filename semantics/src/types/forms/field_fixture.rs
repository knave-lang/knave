use std::rc::Rc;

use rustc_hash::FxHashMap;

use crate::core::{
    BindingArena, BindingId, BindingKind, Expr, FieldLabel, FieldSpelling, Literal, WritingModule,
};
use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::typed_fixtures::TypedProgramFixture;
use crate::types::collected_facts::CollectedFacts;
use crate::types::declarations::Declarations;
use crate::types::expectation::Expectation;
use crate::types::fields::{FieldBounds, FieldRead, FieldVisibility, OpenFieldReads};
use crate::types::forms::form_fixtures::FormFixtures;
use crate::types::forms::{
    Bindings, ChildTyping, DeclaredFieldReads, ExpressionForm, FieldAccess, FieldReadSources,
    LiteralKinds, MacroFieldReads, PlainTypeDisplays, PrivateFields, ShallowResolution,
    StructDeclarations, TypeArguments, TypeFitting,
};
use crate::types::open_read_facts::OpenReadFacts;
use crate::types::passing::PassingTables;
use crate::types::problems::OwnerName;
use crate::types::read_kind::ReadKind;
use crate::types::ty::{GenericId, GenericParam, Type, TypeVar};
use crate::types::typed::TypedExpr;
use crate::types::unifier::{LiteralKind, Unifier};

pub(in crate::types) struct FieldFixture {
    pub(in crate::types) owner: Type,
    pub(in crate::types) literal: Option<LiteralKind>,
    pub(in crate::types) declares_the_field: bool,
    pub(in crate::types) macro_reads: usize,
    unifier: Unifier,
    declarations: Declarations,
    bindings: BindingArena,
    reads: OpenReadFacts,
    generics: FxHashMap<GenericId, GenericParam>,
    collected: CollectedFacts,
}

impl FieldFixture {
    pub(in crate::types) const POINT: BindingId = BindingId::from_index(0);
    pub(in crate::types) const NAME: &str = "point";
    pub(in crate::types) const SHOWN: &str = "shown";
    pub(in crate::types) const SIMILAR: &str = "ages";
    pub(in crate::types) const WITHOUT_THE_FIELD: &str =
        "(export mark) (defstruct mark :ages i64) (defn main ())";

    pub(in crate::types) fn of(owner: Type) -> Self {
        Self {
            owner,
            literal: None,
            declares_the_field: true,
            macro_reads: 0,
            unifier: Unifier::default(),
            declarations: Declarations::default(),
            bindings: BindingArena::default(),
            reads: OpenReadFacts::default(),
            generics: FxHashMap::default(),
            collected: CollectedFacts::default(),
        }
    }

    pub(in crate::types) fn open() -> Self {
        let mut unifier = Unifier::default();
        Self {
            owner: unifier.variables().fresh(),
            unifier,
            ..Self::of(Type::unit())
        }
    }

    pub(in crate::types) fn open_beside(source: &str) -> Self {
        let mut typed = TypedProgramFixture::new(source);
        Self {
            declarations: std::mem::take(&mut typed.program_mut().declarations),
            bindings: std::mem::take(&mut typed.program_mut().bindings),
            ..Self::open()
        }
    }

    pub(in crate::types) fn of_struct_without_the_field() -> Self {
        let fixture = Self::open_beside(Self::WITHOUT_THE_FIELD);
        Self {
            owner: Type::Named(fixture.struct_with(Self::SIMILAR), Vec::new()),
            declares_the_field: false,
            ..fixture
        }
    }

    fn struct_with(&self, field: &str) -> BindingId {
        (self.declarations.types().structs.iter())
            .find_map(|(binding, declared)| declared.field(field).map(|_| binding))
            .expect("the source declares the field")
    }

    pub(in crate::types) fn point() -> Type {
        Type::Named(Self::POINT, vec![Type::bool()])
    }

    pub(in crate::types) fn declared() -> Type {
        Type::unit()
    }

    pub(in crate::types) fn label() -> FieldLabel {
        FieldLabel {
            name: Rc::from("age"),
            span: FormFixtures::span(),
            spelling: FieldSpelling::Keyword,
            written_in: WritingModule::default(),
        }
    }

    pub(in crate::types) fn read(&mut self) -> Result<TypedExpr, Diagnostic> {
        let value = FormFixtures::leaf(Literal::Bool(true));
        let label = Self::label();
        FieldAccess::new(&value, &label, FormFixtures::span()).type_against(self, None)
    }

    pub(in crate::types) fn read_type(&mut self) -> Option<Type> {
        self.read().ok().map(|read| read.ty)
    }

    pub(in crate::types) fn refusal(&mut self) -> Option<String> {
        self.read()
            .err()
            .map(|diagnostic| format!("{diagnostic:?}"))
    }
}

impl ChildTyping for FieldFixture {
    fn type_child(&mut self, _child: &Expr) -> Result<TypedExpr, Diagnostic> {
        Ok(FormFixtures::typed_leaf(
            Literal::Bool(true),
            self.owner.clone(),
        ))
    }
}

impl ShallowResolution for FieldFixture {
    fn shallow(&self, value: &Type) -> Type {
        value.clone()
    }
}

impl LiteralKinds for FieldFixture {
    fn literal_kind(&self, _var: TypeVar) -> Option<LiteralKind> {
        self.literal
    }
}

impl StructDeclarations for FieldFixture {
    fn instantiated_fields(
        &self,
        _binding: BindingId,
        _arguments: &[Type],
    ) -> Vec<(Rc<str>, Type)> {
        unreachable!("a field read reads one declared field")
    }

    fn declared_field_types(&self, _binding: BindingId) -> Vec<&Type> {
        unreachable!("a field read types no field value")
    }

    fn is_struct(&self, binding: BindingId) -> bool {
        binding == Self::POINT || self.declarations.types().structs.get(binding).is_some()
    }

    fn names_struct(&self, _ty: &Type) -> bool {
        unreachable!("a field read peels its owner's borrows")
    }

    fn structs_with_fields(&self, _fields: &[&FieldLabel]) -> Vec<BindingId> {
        unreachable!("a field read takes its candidates from the open reads")
    }
}

impl TypeArguments for FieldFixture {
    fn fresh_arguments(&mut self, _owner: BindingId) -> Vec<Type> {
        vec![Type::bool()]
    }
}

impl TypeFitting for FieldFixture {
    fn fit(
        &mut self,
        _expectation: Expectation,
        _found: &Type,
        _span: Span,
    ) -> Result<(), Diagnostic> {
        Ok(())
    }
}

impl PlainTypeDisplays for FieldFixture {
    fn show(&self, _ty: &Type) -> String {
        Self::SHOWN.to_string()
    }
}

impl FieldReadSources for FieldFixture {
    fn field_bounds(&self) -> FieldBounds<'_> {
        let tables = PassingTables {
            declarations: &self.declarations,
            bindings: &self.bindings,
            generics: &self.generics,
            collected: &self.collected,
            enclosing: None,
        };
        FieldBounds::new(&self.unifier, tables)
    }

    fn open_field_reads(&mut self) -> OpenFieldReads<'_> {
        OpenFieldReads::new(&mut self.unifier, &mut self.reads, &self.declarations)
    }
}

impl PrivateFields for FieldFixture {
    fn field_visibility(&self) -> FieldVisibility<'_> {
        FieldVisibility::new(&self.declarations, &self.bindings)
    }
}

impl DeclaredFieldReads for FieldFixture {
    fn declared_read(
        &self,
        _owner: BindingId,
        _field: &str,
        _arguments: &[Type],
    ) -> Option<FieldRead> {
        (self.declares_the_field).then(|| FieldRead {
            read: Self::declared(),
            kind: ReadKind::Value,
        })
    }
}

impl Bindings for FieldFixture {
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

impl MacroFieldReads for FieldFixture {
    fn record_macro_field_read(&mut self, _label: &FieldLabel, _span: Span) {
        self.macro_reads += 1;
    }
}
