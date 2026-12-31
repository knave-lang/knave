use std::iter;

use super::ClosureKind;
use super::PrimitiveType;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum KernelForm {
    Expression(ExpressionForm),
    Definition(DefinitionForm),
    Local,
    Macro,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ExpressionForm {
    Fn,
    Recur,
    Try,
    Infer,
    Leaf(LeafForm),
    Borrow(ReferenceKind),
    Deref,
    Control(ControlForm),
    Struct(StructForm),
    Match,
    Collection(CollectionForm),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum LeafForm {
    Quote,
    Rust,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ControlForm {
    Do,
    If,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum CollectionForm {
    Assoc,
    MapAt,
    PushAt,
    SetAt,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum StructForm {
    New,
    Field,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum DefinitionForm {
    Def,
    Type,
    Struct,
    Enum,
    Derive,
    RustTrait,
    RustType,
    Trait,
    Impl,
    Use,
    Export,
    MismatchHelp,
    TextView,
}

struct KernelFormRow {
    form: KernelForm,
    name: &'static str,
    shape: &'static str,
}

impl KernelForm {
    const ROWS: [KernelFormRow; 33] = [
        KernelFormRow {
            form: KernelForm::Expression(ExpressionForm::Fn),
            name: "fn",
            shape: "(fn (parameter ...) body ...)",
        },
        KernelFormRow {
            form: KernelForm::Definition(DefinitionForm::Def),
            name: "def",
            shape: "(def name value)",
        },
        KernelFormRow {
            form: KernelForm::Local,
            name: "local",
            shape: "(local name value)",
        },
        KernelFormRow {
            form: KernelForm::Expression(ExpressionForm::Control(ControlForm::Do)),
            name: "do",
            shape: "(do form ...)",
        },
        KernelFormRow {
            form: KernelForm::Expression(ExpressionForm::Control(ControlForm::If)),
            name: "if",
            shape: "(if test then else)",
        },
        KernelFormRow {
            form: KernelForm::Definition(DefinitionForm::Type),
            name: "type",
            shape: "(type name type)",
        },
        KernelFormRow {
            form: KernelForm::Definition(DefinitionForm::Struct),
            name: "struct",
            shape: "(struct (name parameter ...) (field type) ...)",
        },
        KernelFormRow {
            form: KernelForm::Definition(DefinitionForm::Enum),
            name: "enum",
            shape: "(enum (name parameter ...) (rust \"Path\")? case ...)",
        },
        KernelFormRow {
            form: KernelForm::Definition(DefinitionForm::Derive),
            name: "derive",
            shape: "(derive type trait ...)",
        },
        KernelFormRow {
            form: KernelForm::Expression(ExpressionForm::Match),
            name: "match",
            shape: "(match value (pattern body ...) ...)",
        },
        KernelFormRow {
            form: KernelForm::Expression(ExpressionForm::Collection(CollectionForm::Assoc)),
            name: "assoc-at",
            shape: "(assoc-at value step ... item)",
        },
        KernelFormRow {
            form: KernelForm::Expression(ExpressionForm::Collection(CollectionForm::MapAt)),
            name: "map-at",
            shape: "(map-at operation value argument ...)",
        },
        KernelFormRow {
            form: KernelForm::Expression(ExpressionForm::Collection(CollectionForm::PushAt)),
            name: "push-at!",
            shape: "(push-at! target item)",
        },
        KernelFormRow {
            form: KernelForm::Expression(ExpressionForm::Collection(CollectionForm::SetAt)),
            name: "set-at!",
            shape: "(set-at! place step ... item)",
        },
        KernelFormRow {
            form: KernelForm::Expression(ExpressionForm::Struct(StructForm::New)),
            name: "new",
            shape: "(new name (field value) ...) or (new _ base (field value) ...)",
        },
        KernelFormRow {
            form: KernelForm::Expression(ExpressionForm::Struct(StructForm::Field)),
            name: "field",
            shape: "(field value name)",
        },
        KernelFormRow {
            form: KernelForm::Expression(ExpressionForm::Borrow(ReferenceKind::Shared)),
            name: "ref",
            shape: "(ref value)",
        },
        KernelFormRow {
            form: KernelForm::Expression(ExpressionForm::Borrow(ReferenceKind::Mutable)),
            name: "mut",
            shape: "(mut place)",
        },
        KernelFormRow {
            form: KernelForm::Expression(ExpressionForm::Deref),
            name: "deref",
            shape: "(deref value)",
        },
        KernelFormRow {
            form: KernelForm::Expression(ExpressionForm::Leaf(LeafForm::Quote)),
            name: "quote",
            shape: "(quote form)",
        },
        KernelFormRow {
            form: KernelForm::Macro,
            name: "macro",
            shape: "(macro (form) body ...)",
        },
        KernelFormRow {
            form: KernelForm::Expression(ExpressionForm::Leaf(LeafForm::Rust)),
            name: "rust",
            shape: "(rust \"template\" type (lent view \"template\")? (target \"template\") ...)",
        },
        KernelFormRow {
            form: KernelForm::Definition(DefinitionForm::RustTrait),
            name: "rust-trait",
            shape: "(rust-trait name \"Path\" (requires trait ...)? (method name type)? (help \"text\")? type ...)",
        },
        KernelFormRow {
            form: KernelForm::Definition(DefinitionForm::MismatchHelp),
            name: "mismatch-help",
            shape: "(mismatch-help expected found \"help\")",
        },
        KernelFormRow {
            form: KernelForm::Definition(DefinitionForm::TextView),
            name: "text-view",
            shape: "(text-view lent view \"template\")",
        },
        KernelFormRow {
            form: KernelForm::Definition(DefinitionForm::RustType),
            name: "rust-type",
            shape: "(rust-type (name parameter ...) \"template\" (type \"template\") ...)",
        },
        KernelFormRow {
            form: KernelForm::Expression(ExpressionForm::Recur),
            name: "recur",
            shape: "(recur argument ...)",
        },
        KernelFormRow {
            form: KernelForm::Expression(ExpressionForm::Try),
            name: "try",
            shape: "(try expression)",
        },
        KernelFormRow {
            form: KernelForm::Expression(ExpressionForm::Infer),
            name: "infer",
            shape: "(infer expression)",
        },
        KernelFormRow {
            form: KernelForm::Definition(DefinitionForm::Trait),
            name: "trait",
            shape: "(trait name (method type) ...)",
        },
        KernelFormRow {
            form: KernelForm::Definition(DefinitionForm::Impl),
            name: "impl",
            shape: "(impl trait type (method (parameter ...) body ...) ...)",
        },
        KernelFormRow {
            form: KernelForm::Definition(DefinitionForm::Use),
            name: "use",
            shape: "(use module name ...)",
        },
        KernelFormRow {
            form: KernelForm::Definition(DefinitionForm::Export),
            name: "export",
            shape: "(export name ...)",
        },
    ];

    pub fn all() -> impl Iterator<Item = KernelForm> {
        Self::ROWS.iter().map(|row| row.form)
    }

    pub fn name(self) -> &'static str {
        self.row().name
    }

    pub fn shape(self) -> &'static str {
        self.row().shape
    }

    fn row(self) -> &'static KernelFormRow {
        Self::ROWS
            .iter()
            .find(|row| row.form == self)
            .expect("every kernel form has a row in the kernel form table")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum KernelType {
    Function(ClosureKind),
    Reference(ReferenceKind),
    Form(KernelTypeForm),
    Primitive(PrimitiveType),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum KernelTypeForm {
    Where,
    With,
    Has,
    Hole,
    Owned,
}

impl KernelTypeForm {
    const ALL: [KernelTypeForm; 5] = [
        KernelTypeForm::Where,
        KernelTypeForm::With,
        KernelTypeForm::Has,
        KernelTypeForm::Hole,
        KernelTypeForm::Owned,
    ];

    fn name(self) -> &'static str {
        match self {
            KernelTypeForm::Where => "where",
            KernelTypeForm::With => "with",
            KernelTypeForm::Has => "has",
            KernelTypeForm::Hole => "_",
            KernelTypeForm::Owned => "own",
        }
    }

    fn shape(self) -> &'static str {
        match self {
            KernelTypeForm::Where => "(where (variable (variable trait ...) ...) type)",
            KernelTypeForm::With => "(with type type)",
            KernelTypeForm::Has => "(has :field type)",
            KernelTypeForm::Hole => "_",
            KernelTypeForm::Owned => "(own str)",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ReferenceKind {
    Shared,
    Mutable,
}

impl ReferenceKind {
    pub fn keyword(self) -> &'static str {
        match self {
            ReferenceKind::Shared => "ref",
            ReferenceKind::Mutable => "mut",
        }
    }

    fn shape(self) -> &'static str {
        match self {
            ReferenceKind::Shared => "(ref type)",
            ReferenceKind::Mutable => "(mut type)",
        }
    }
}

impl KernelType {
    pub fn all() -> impl Iterator<Item = KernelType> {
        [
            KernelType::Function(ClosureKind::Fn),
            KernelType::Function(ClosureKind::FnMut),
            KernelType::Function(ClosureKind::FnOnce),
            KernelType::Reference(ReferenceKind::Shared),
            KernelType::Reference(ReferenceKind::Mutable),
        ]
        .into_iter()
        .chain(KernelTypeForm::ALL.map(KernelType::Form))
        .chain(PrimitiveType::writable().map(KernelType::Primitive))
    }

    pub fn shape(self) -> &'static str {
        match self {
            KernelType::Function(kind) => kind.shape(),
            KernelType::Reference(kind) => kind.shape(),
            KernelType::Form(form) => form.shape(),
            KernelType::Primitive(_) => self.name(),
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            KernelType::Function(kind) => kind.name(),
            KernelType::Reference(kind) => kind.keyword(),
            KernelType::Form(form) => form.name(),
            KernelType::Primitive(primitive) => primitive.names().shown(),
        }
    }

    pub fn names(self) -> impl Iterator<Item = &'static str> {
        iter::once(self.name()).chain(self.differing_spelling())
    }

    pub fn named(name: &str) -> Option<KernelType> {
        Self::all().find(|kernel_type| kernel_type.names().any(|each| each == name))
    }

    fn differing_spelling(self) -> Option<&'static str> {
        match self {
            KernelType::Primitive(primitive) => primitive.names().differing_spelling(),
            _ => None,
        }
    }
}

pub struct KernelConstants;

impl KernelConstants {
    pub const BOOLEANS: [(&'static str, bool); 2] = [("true", true), ("false", false)];
}

pub struct FunctionTypeTraits;

impl FunctionTypeTraits {
    pub const ALLOWED: [&'static str; 3] = ["Clone", "Copy", "Debug"];
}

pub struct StructDerives;

impl StructDerives {
    pub const COPY: &'static str = "Copy";
    pub const INFERRED: [&'static str; 5] = ["Clone", "Copy", "PartialEq", "Eq", "Hash"];
    pub const UNSEEN_WHEN_ADDED: [&'static str; 2] = ["Eq", "Hash"];
    pub const DERIVABLE: [&'static str; 8] = [
        "Clone",
        "Copy",
        "Debug",
        "PartialEq",
        "Eq",
        "PartialOrd",
        "Ord",
        "Hash",
    ];
    const REQUIRED: [(&'static str, &'static str); 5] = [
        ("Copy", "Clone"),
        ("Eq", "PartialEq"),
        ("PartialOrd", "PartialEq"),
        ("Ord", "Eq"),
        ("Ord", "PartialOrd"),
    ];

    const ATTRIBUTE_OPENING: &'static str = "#[derive(";
    const ATTRIBUTE_CLOSING: &'static str = ")]";

    pub fn attribute(derives: &[&str]) -> String {
        format!(
            "{}{}{}",
            Self::ATTRIBUTE_OPENING,
            derives.join(", "),
            Self::ATTRIBUTE_CLOSING
        )
    }

    pub fn is_attribute(line: &str) -> bool {
        line.trim_start().starts_with(Self::ATTRIBUTE_OPENING)
    }

    pub fn derive_name(path: &str) -> &str {
        path.rsplit("::").next().unwrap_or(path)
    }

    pub fn brings(listed: &str, derived: &str) -> bool {
        listed == derived
            || Self::REQUIRED
                .iter()
                .any(|(requirer, required)| *requirer == listed && Self::brings(required, derived))
    }
}

#[cfg(test)]
mod tests {
    use super::{KernelType, KernelTypeForm, StructDerives};
    use crate::core::PrimitiveType;

    #[test]
    fn a_written_attribute_reads_as_an_attribute() {
        let attribute = StructDerives::attribute(&["Clone", "PartialEq"]);
        assert_eq!(attribute, "#[derive(Clone, PartialEq)]");
        assert!(StructDerives::is_attribute(&format!("    {attribute}")));
        assert!(!StructDerives::is_attribute("struct Badge {"));
    }

    #[test]
    fn a_primitive_type_has_its_name_as_shape() {
        let integer = KernelType::Primitive(PrimitiveType::I64);
        assert_eq!(integer.shape(), integer.name());
    }

    #[test]
    fn a_field_bound_shows_its_field_and_type() {
        assert_eq!(
            KernelType::Form(KernelTypeForm::Has).shape(),
            "(has :field type)"
        );
    }
}
