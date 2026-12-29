use std::rc::Rc;

use super::{
    BindingArena, BindingId, Expr, FieldLabel, ImplementorRow, ImplementorRows, Lambda, LintFacts,
    MismatchHelp, ModuleExports, ModuleId, ModulePath, ParameterMarks, ParsedTemplate,
    PrimitiveType, PrintFormat, RustDrop, StructuralClause, TextOrigin, TextView, TypeBinder,
    TypeBound, TypeExpr, TypeExprKind,
};
use crate::rust_trait_path::RustTraitPath;
use crate::source::{SourceId, Span};

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(bound(deserialize = "'de: 'static"))]
pub struct Item {
    pub kind: ItemKind,
    pub span: Span,
    pub hidden: bool,
}

pub const RUST_TRAIT_METHOD_MARKER: &str = "method";
pub const RUST_TRAIT_HELP_MARKER: &str = "help";
pub const RUST_TRAIT_ASSOCIATED_MARKER: &str = "associated";
pub const RUST_TRAIT_STRUCTURAL_MARKER: &str = "structural";
pub const RUST_TRAIT_REQUIRES_MARKER: &str = "requires";
pub const RUST_TRAIT_INCLUDES_MARKER: &str = "includes";

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct RustTraitAssociatedType {
    pub binding: BindingId,
    #[serde(deserialize_with = "crate::shared_text::SharedText::decode")]
    pub parameter: Rc<str>,
    #[serde(deserialize_with = "crate::shared_text::SharedText::decode")]
    pub rust_name: Rc<str>,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct AssociatedValue {
    pub binding: BindingId,
    pub value: TypeExpr,
    pub span: Span,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct RustTraitImplementor {
    pub implementor: TypeExpr,
    pub associated: Vec<AssociatedValue>,
}

impl ImplementorRow for RustTraitImplementor {
    fn primitive(&self) -> Option<PrimitiveType> {
        match self.implementor.kind() {
            TypeExprKind::Primitive(primitive) => Some(*primitive),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct TraitRelations {
    pub requires: Vec<RequiredTrait>,
    pub included: Option<BindingId>,
}

impl TraitRelations {
    pub fn included_clause(&self, mut name_of: impl FnMut(BindingId) -> String) -> Option<String> {
        let included = name_of(self.included?);
        Some(format!("({RUST_TRAIT_INCLUDES_MARKER} {included})"))
    }
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct RequiredTrait {
    pub bound: TypeBound,
    pub span: Span,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(bound(deserialize = "'de: 'static"))]
pub struct RustTraitDeclaration {
    pub binding: BindingId,
    #[serde(deserialize_with = "crate::shared_text::SharedText::decode")]
    pub path: Rc<str>,
    pub resolved_path: RustTraitPath,
    pub self_variable: BindingId,
    pub methods: Vec<TraitMethod>,
    #[serde(deserialize_with = "crate::shared_text::SharedText::decode_optional")]
    pub help: Option<Rc<str>>,
    pub relations: TraitRelations,
    pub structural: Option<StructuralClause>,
    pub associated: Vec<RustTraitAssociatedType>,
    pub implementors: ImplementorRows<RustTraitImplementor>,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct EnumDefiner {
    #[serde(deserialize_with = "crate::shared_text::SharedText::decode")]
    pub name: Rc<str>,
    pub flat_fields: bool,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(bound(deserialize = "'de: 'static"))]
pub enum ItemKind {
    Def(BindingId, Rc<Expr>),
    Signature(BindingId, TypeExpr),
    Struct(BindingId, Vec<TypeBinder>, Vec<(FieldLabel, TypeExpr)>),
    Enum(
        BindingId,
        Vec<TypeBinder>,
        Vec<VariantDeclaration>,
        Option<EnumRust>,
        Option<EnumDefiner>,
    ),
    Derive(BindingId, Span, Vec<(BindingId, Span)>),
    RustTrait(RustTraitDeclaration),
    Trait(
        BindingId,
        #[serde(deserialize_with = "crate::shared_text::SharedText::decode")] Rc<str>,
        BindingId,
        Vec<TypeBound>,
        Vec<TraitAssociatedType>,
        Vec<TraitMethod>,
    ),
    Impl(
        BindingId,
        TypeExpr,
        Vec<ImplAssociatedType>,
        Vec<ImplMethod>,
    ),
    RustType(RustTypeDeclaration),
    MismatchHelp(MismatchHelp),
    TextView(TextView),
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct RustTypeDeclaration {
    pub binding: BindingId,
    pub binders: Vec<TypeBinder>,
    pub marks: ParameterMarks,
    pub template: Rc<ParsedTemplate>,
    pub clauses: Vec<(TypeExpr, Rc<ParsedTemplate>)>,
    pub format: PrintFormat,
    pub drop: RustDrop,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct TraitAssociatedType {
    pub binding: BindingId,
    #[serde(deserialize_with = "crate::shared_text::SharedText::decode")]
    pub name: Rc<str>,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct ImplAssociatedType {
    pub trait_type: BindingId,
    #[serde(deserialize_with = "crate::shared_text::SharedText::decode")]
    pub name: Rc<str>,
    pub value: TypeExpr,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct TraitMethod {
    pub binding: BindingId,
    pub signature: TypeExpr,
    pub default: Option<BindingId>,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct ImplMethod {
    pub binding: BindingId,
    pub trait_method: BindingId,
    #[serde(deserialize_with = "crate::shared_text::SharedText::decode")]
    pub name: Rc<str>,
    pub lambda: Rc<Lambda>,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct EnumRust {
    #[serde(deserialize_with = "crate::shared_text::SharedText::decode")]
    pub path: Rc<str>,
    pub template: Rc<ParsedTemplate>,
    pub template_clause: bool,
    pub bare: bool,
    pub drop: RustDrop,
}

impl EnumRust {
    pub const CLAUSE: &'static str = "rust";
    pub const BARE_WORD: &'static str = "bare";

    pub fn clause(&self) -> String {
        let bare = self.bare.then(|| Self::BARE_WORD.to_string());
        let parts: Vec<String> = [Self::CLAUSE.to_string(), format!("{:?}", self.path)]
            .into_iter()
            .chain(bare)
            .chain(self.drop.clause())
            .collect();
        format!("({})", parts.join(" "))
    }
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct VariantDeclaration {
    pub binding: BindingId,
    #[serde(deserialize_with = "crate::shared_text::SharedText::decode")]
    pub name: Rc<str>,
    pub payload: VariantPayload,
    pub span: Span,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub enum VariantPayload {
    None,
    Positional(Vec<TypeExpr>),
    Named(Vec<(FieldLabel, TypeExpr)>),
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(bound(deserialize = "'de: 'static"))]
pub struct CoreModule {
    pub id: ModuleId,
    pub path: ModulePath,
    pub source: SourceId,
    pub items: Vec<Item>,
    exports: ModuleExports,
    #[serde(deserialize_with = "crate::shared_text::SharedText::decode_optional")]
    pub library: Option<Rc<str>>,
    pub origin: TextOrigin,
    #[serde(skip)]
    pub lint_facts: LintFacts,
}

impl ItemKind {
    pub fn printed_row(&self, type_expr: impl FnMut(&TypeExpr) -> String) -> Option<String> {
        match self {
            Self::MismatchHelp(help) => Some(help.printed(type_expr)),
            Self::TextView(view) => Some(view.printed(type_expr)),
            _ => None,
        }
    }

    pub fn declared_type(&self) -> Option<(BindingId, &[TypeBinder])> {
        match self {
            Self::Struct(binding, binders, _) | Self::Enum(binding, binders, ..) => {
                Some((*binding, binders))
            }
            Self::RustType(declaration) => Some((declaration.binding, &declaration.binders)),
            _ => None,
        }
    }

    pub fn method_bodies(&self) -> Vec<BindingId> {
        match self {
            Self::Impl(_, _, _, methods) => methods.iter().map(|method| method.binding).collect(),
            Self::Trait(_, _, _, _, _, methods) => {
                methods.iter().filter_map(|method| method.default).collect()
            }
            _ => Vec::new(),
        }
    }
}

impl CoreModule {
    pub fn new(id: ModuleId, path: ModulePath, source: SourceId) -> Self {
        Self {
            id,
            path,
            source,
            items: Vec::new(),
            exports: ModuleExports::default(),
            library: None,
            origin: TextOrigin::Written,
            lint_facts: LintFacts::default(),
        }
    }

    pub fn embedded(id: ModuleId, path: ModulePath, source: SourceId) -> Self {
        Self {
            origin: TextOrigin::Embedded,
            ..Self::new(id, path, source)
        }
    }

    pub fn first_form_or_file_start(&self) -> Span {
        self.first_form()
            .unwrap_or_else(|| Span::new(self.source, 0..0))
    }

    fn first_form(&self) -> Option<Span> {
        let first_item = self.items.first().map(|item| item.span);
        first_item.or_else(|| self.lint_facts.imports().first().map(|import| import.span))
    }

    pub fn is_embedded(&self) -> bool {
        self.origin == TextOrigin::Embedded
    }

    pub fn exports(&self) -> &ModuleExports {
        &self.exports
    }

    pub fn push_export(&mut self, binding: BindingId, written: &Rc<str>, arena: &BindingArena) {
        self.exports.push(binding, written, arena);
    }

    pub fn definitions(&self) -> impl Iterator<Item = (BindingId, &Rc<Expr>)> {
        self.items.iter().filter_map(|item| match &item.kind {
            ItemKind::Def(binding, value) => Some((*binding, value)),
            _ => None,
        })
    }
}
