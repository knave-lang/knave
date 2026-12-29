use crate::diagnostic::{Diagnostic, DiagnosticCode, Label};
use crate::language::Language;
use crate::source::Span;

pub struct RunProblems;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UninterpretedForm(&'static str);

impl RunProblems {
    pub fn uninterpreted(form: UninterpretedForm, span: Span) -> Diagnostic {
        Self::compilable(form.title(), span)
    }

    pub fn main_parameter(span: Span) -> Diagnostic {
        Self::refused(UninterpretedForm::MAIN_PARAMETER.title(), span)
            .with_help("remove the parameter from `main`")
    }

    pub fn unknown_native(name: &str, span: Span) -> Diagnostic {
        Self::compilable(format!("the interpreter has no native `{name}`"), span)
    }

    pub fn native_of_other_types(name: &str, span: Span) -> Diagnostic {
        Self::compilable(
            format!("the interpreter's native `{name}` does not take these types"),
            span,
        )
    }

    pub fn native_of_other_template(name: &str, span: Span) -> Diagnostic {
        Self::compilable(
            format!("the interpreter's native `{name}` does not match this Rust template"),
            span,
        )
    }

    fn compilable(title: String, span: Span) -> Diagnostic {
        Self::refused(title, span).with_help(format!(
            "compile the program instead, with `{} run`",
            Language::NAME
        ))
    }

    fn refused(title: String, span: Span) -> Diagnostic {
        Diagnostic::error(
            DiagnosticCode::UNINTERPRETED_FORM,
            title,
            Label::new(span, "the program reaches it here"),
        )
    }
}

impl UninterpretedForm {
    pub const TRAIT_CALL: Self = Self("a call of a trait's method");
    pub const TRAIT_OBJECT: Self = Self("a trait object");
    pub const RUST_TEMPLATE: Self = Self("a `rust` template that the program writes");
    pub const SYNTHETIC_TEMPLATE: Self = Self("this operation on a collection or a text");
    pub const COLLECTION_WRITE: Self = Self("a write to an item of a collection");
    pub const MAP_UPDATE: Self = Self("an update of a map");
    pub const NUMBER_OF_OPEN_TYPE: Self = Self("a number of this type");
    pub const FIELD_OF_FOREIGN_TYPE: Self = Self("a read of a field of this type");
    pub const VALUE_WITH_DESTRUCTOR: Self = Self("a value whose type has a destructor");
    const MAIN_PARAMETER: Self = Self("a `main` that takes a parameter");
    pub const MAIN_RESULT: Self = Self("a `main` that returns a `result`");

    fn title(self) -> String {
        format!("the interpreter cannot run {}", self.0)
    }
}
