use super::called_templates::CalledTemplates;
use super::plan::EmitPlan;
use crate::core::{ParsedTemplate, TemplateExpression};
use crate::types::{PassedCall, TypedExpr, TypedExprKind, TypedProgram, TypedStructExpr};

#[derive(Clone, Copy)]
pub(super) struct ConstructedValues<'a> {
    templates: CalledTemplates<'a>,
}

impl<'a> ConstructedValues<'a> {
    pub(super) fn new(program: &'a TypedProgram, plan: &'a EmitPlan<'a>) -> Self {
        Self {
            templates: CalledTemplates::new(program, plan),
        }
    }

    pub(super) fn parts<'e>(&self, value: &'e TypedExpr) -> Option<Vec<&'e TypedExpr>> {
        match &value.kind {
            TypedExprKind::Borrow(_, borrowed) => Some(vec![borrowed]),
            TypedExprKind::Variant(_, payloads, _) => Some(payloads.iter().collect()),
            TypedExprKind::Struct(TypedStructExpr::New(_, fields)) => {
                Some(fields.iter().map(|(_, field)| field).collect())
            }
            _ => self.template_parts(value),
        }
    }

    fn template_parts<'e>(&self, value: &'e TypedExpr) -> Option<Vec<&'e TypedExpr>> {
        let PassedCall { callee, arguments } = PassedCall::of(value)?;
        let template = self.templates.of(callee)?;
        Self::is_constructor(&template.template)
            .then(|| arguments.iter().map(|argument| &argument.value).collect())
    }

    pub(super) fn is_constructor(template: &str) -> bool {
        let parsed =
            ParsedTemplate::parse(template).expect("the expansion stage checked the template");
        parsed
            .operation()
            .expression()
            .is_ok_and(|expression| !expression.any(&Self::computes))
    }

    fn computes(expression: &TemplateExpression) -> bool {
        !matches!(
            expression,
            TemplateExpression::Placeholder(_)
                | TemplateExpression::Reference { mutable: false, .. }
                | TemplateExpression::Group(_)
                | TemplateExpression::Tuple(_)
                | TemplateExpression::Array(_)
        )
    }
}

#[cfg(test)]
mod tests {
    use super::ConstructedValues;

    #[test]
    fn a_template_of_delimiters_around_its_arguments_is_a_constructor() {
        for template in ["{0}", "&{0}", "({0})", "({0}, {1})", "&[{0}, ({1},)]"] {
            assert!(ConstructedValues::is_constructor(template), "{template}");
        }
    }

    #[test]
    fn a_template_that_computes_is_no_constructor() {
        for template in [
            "&mut {0}",
            "{0}[{1}]",
            "&[{0}, 1]",
            "{0}({1})",
            "&[{0}.len()]",
        ] {
            assert!(!ConstructedValues::is_constructor(template), "{template}");
        }
    }
}
