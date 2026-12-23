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

    pub(super) fn array_length(&self, value: &TypedExpr) -> Option<usize> {
        let template = self.templates.of(PassedCall::of(value)?.callee)?;
        Self::written_length(&template.template)
    }

    pub(super) fn is_constructor(template: &str) -> bool {
        Self::parsed(template)
            .operation()
            .expression()
            .is_ok_and(Self::constructs)
    }

    fn written_length(template: &str) -> Option<usize> {
        let parsed = Self::parsed(template);
        let operation = parsed.operation();
        let expression = operation.expression().ok()?;
        Self::borrowed_items(expression).map(<[_]>::len)
    }

    fn parsed(template: &str) -> ParsedTemplate {
        ParsedTemplate::parse(template).expect("the expansion stage checked the template")
    }

    fn constructs(expression: &TemplateExpression) -> bool {
        let is_placeholder = |part: &TemplateExpression| part.placeholder().is_some();
        if let Some(items) = Self::borrowed_items(expression) {
            return items.iter().all(is_placeholder);
        }
        match expression.unwrapped() {
            TemplateExpression::Placeholder(_) => true,
            TemplateExpression::Reference {
                mutable: false,
                value,
            } => is_placeholder(value),
            TemplateExpression::Tuple(parts) => parts.iter().all(is_placeholder),
            _ => false,
        }
    }

    fn borrowed_items<'e, 't>(
        expression: &'e TemplateExpression<'t>,
    ) -> Option<&'e [TemplateExpression<'t>]> {
        match expression.unwrapped() {
            TemplateExpression::Reference {
                mutable: false,
                value,
            } => match value.unwrapped() {
                TemplateExpression::Array(items) => Some(items),
                _ => None,
            },
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ConstructedValues;

    #[test]
    fn a_template_of_delimiters_around_its_arguments_is_a_constructor() {
        for template in ["{0}", "&{0}", "({0})", "({0}, {1})", "&[{0}, ({1})]", "&[]"] {
            assert!(ConstructedValues::is_constructor(template), "{template}");
        }
    }

    #[test]
    fn a_template_that_borrows_an_array_writes_its_length() {
        for (template, length) in [("&[{0}]", 1), ("(&[{0}.len(), 2])", 2), ("&[&[{0}, 1]]", 1)] {
            assert_eq!(
                ConstructedValues::written_length(template),
                Some(length),
                "{template}"
            );
        }
        for template in ["{0}", "[{0}]", "&{0}", "&mut [{0}]", "&[{0}].len()"] {
            assert_eq!(
                ConstructedValues::written_length(template),
                None,
                "{template}"
            );
        }
    }

    #[test]
    fn a_template_that_computes_or_nests_is_no_constructor() {
        for template in [
            "&mut {0}",
            "{0}[{1}]",
            "&[{0}, 1]",
            "{0}({1})",
            "&[{0}.len()]",
            "&[&[{0}]]",
            "&[({0}, {1})]",
            "[{0}]",
        ] {
            assert!(!ConstructedValues::is_constructor(template), "{template}");
        }
    }
}
