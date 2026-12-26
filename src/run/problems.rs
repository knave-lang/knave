use crate::diagnostic::{Diagnostic, DiagnosticCode, Label};
use crate::language::Language;
use crate::source::Span;

pub struct RunProblems;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UninterpretedForm {
    TraitCall,
    TraitObject,
    RustTemplate,
    SyntheticTemplate,
    CollectionWrite,
    MapUpdate,
    NumberOfOpenType,
    FieldOfForeignType,
    ValueWithDestructor,
    MainResult,
}

impl RunProblems {
    pub fn uninterpreted(form: UninterpretedForm, span: Span) -> Diagnostic {
        Self::refused(
            format!("the interpreter cannot run {}", form.described()),
            span,
        )
    }

    pub fn unknown_native(name: &str, span: Span) -> Diagnostic {
        Self::refused(format!("the interpreter has no native `{name}`"), span)
    }

    pub fn native_of_other_types(name: &str, span: Span) -> Diagnostic {
        Self::refused(
            format!("the interpreter's native `{name}` does not take these types"),
            span,
        )
    }

    pub fn native_of_other_template(name: &str, span: Span) -> Diagnostic {
        Self::refused(
            format!("the interpreter's native `{name}` does not match this Rust template"),
            span,
        )
    }

    fn refused(title: String, span: Span) -> Diagnostic {
        Diagnostic::error(
            DiagnosticCode::UNINTERPRETED_FORM,
            title,
            Label::new(span, "the program reaches it here"),
        )
        .with_help(format!(
            "compile the program instead, with `{} run`",
            Language::NAME
        ))
    }
}

impl UninterpretedForm {
    fn described(self) -> &'static str {
        match self {
            Self::TraitCall => "a call of a trait's method",
            Self::TraitObject => "a trait object",
            Self::RustTemplate => "a `rust` template that the program writes",
            Self::SyntheticTemplate => "this operation on a collection or a text",
            Self::CollectionWrite => "a write to an item of a collection",
            Self::MapUpdate => "an update of a map",
            Self::NumberOfOpenType => "a number of this type",
            Self::FieldOfForeignType => "a read of a field of this type",
            Self::ValueWithDestructor => "a value whose type has a destructor",
            Self::MainResult => "a `main` that returns a `result`",
        }
    }
}
