use crate::core::{ParsedTemplate, Piece};
use crate::diagnostic::{Diagnostic, DiagnosticCode, Label};
use crate::source::Span;

pub struct UnknownTypeParameter<'t> {
    placeholder: &'t Piece,
    name: &'t str,
    parameters: &'t [String],
}

impl<'t> UnknownTypeParameter<'t> {
    pub fn first_in(template: &'t ParsedTemplate, parameters: &'t [String]) -> Option<Self> {
        template.pieces().iter().find_map(|placeholder| {
            let name = placeholder.type_parameter()?;
            let is_known = parameters.iter().any(|parameter| parameter == name);
            (!is_known).then_some(Self {
                placeholder,
                name,
                parameters,
            })
        })
    }

    pub fn at(&self, span: Span) -> Diagnostic {
        Diagnostic::error(
            DiagnosticCode::TYPE_PARAMETER_PLACEHOLDER,
            format!("`{}` names no type parameter", self.placeholder.written()),
            Label::new(span, "this template's `where` has no such type parameter"),
        )
        .with_help(self.help())
    }

    fn help(&self) -> String {
        if self.parameters.is_empty() {
            return format!("add `({})` to the template's `where`", self.name);
        }
        let names: Vec<String> = self
            .parameters
            .iter()
            .map(|parameter| format!("`{parameter}`"))
            .collect();
        format!("the type parameters are {}", names.join(", "))
    }
}
