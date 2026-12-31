use crate::core::Piece;
use crate::diagnostic::{Diagnostic, DiagnosticCode, Label};
use crate::source::Span;

pub(super) struct TypeParameterProblems<'p> {
    parameters: &'p [String],
    template: Span,
}

impl<'p> TypeParameterProblems<'p> {
    pub(super) fn new(parameters: &'p [String], template: Span) -> Self {
        Self {
            parameters,
            template,
        }
    }

    pub(super) fn unknown(&self, name: &str, placeholder: &Piece) -> Diagnostic {
        Diagnostic::error(
            DiagnosticCode::TYPE_PARAMETER_PLACEHOLDER,
            format!("`{}` names no type parameter", placeholder.written()),
            Label::new(
                self.template,
                "this template's `where` has no such type parameter",
            ),
        )
        .with_help(self.help(name))
    }

    fn help(&self, name: &str) -> String {
        if self.parameters.is_empty() {
            return format!("add `({name})` to the template's `where`");
        }
        let names: Vec<String> = self
            .parameters
            .iter()
            .map(|parameter| format!("`{parameter}`"))
            .collect();
        format!("the type parameters are {}", names.join(", "))
    }
}
