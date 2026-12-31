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
        let unknown = (template.pieces().iter())
            .filter_map(|placeholder| Some((placeholder.type_parameter()?, placeholder)))
            .find(|(name, _)| !self.parameters().any(|parameter| parameter == *name));
        match unknown {
            Some((name, placeholder)) => {
                let parameters: Vec<String> = self.parameters().map(str::to_string).collect();
                Err(TypeParameterProblems::new(&parameters, span).unknown(name, placeholder))
            }
            None => Ok(()),
        }
    }

    fn parameters(&self) -> impl Iterator<Item = &str> {
        (WhereBinders::of(self.type_expr).iter())
            .map(|binder| self.bindings.get(binder.variable).name())
    }
}
