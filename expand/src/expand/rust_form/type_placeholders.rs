use crate::core::{BindingArena, ParsedTemplate, TypeExpr, WhereBinders};
use crate::diagnostic::Diagnostic;
use crate::expand::type_parameter_problems::TypeParameterProblems;
use crate::source::Span;

pub(super) struct TypePlaceholders<'t> {
    bindings: &'t BindingArena,
    type_expr: &'t TypeExpr,
}

impl<'t> TypePlaceholders<'t> {
    pub(super) fn new(bindings: &'t BindingArena, type_expr: &'t TypeExpr) -> Self {
        Self {
            bindings,
            type_expr,
        }
    }

    pub(super) fn check(&self, template: &ParsedTemplate, span: Span) -> Result<(), Diagnostic> {
        let parameters: Vec<String> = (WhereBinders::of(self.type_expr).iter())
            .map(|binder| self.bindings.get(binder.variable).name().to_string())
            .collect();
        for placeholder in template.pieces() {
            if let Some(name) = placeholder.type_parameter()
                && !parameters.iter().any(|parameter| parameter == name)
            {
                let problems = TypeParameterProblems::new(&parameters, span);
                return Err(problems.unknown(name, placeholder));
            }
        }
        Ok(())
    }
}
