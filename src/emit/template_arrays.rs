use std::rc::Rc;

use super::called_templates::CalledTemplates;
use super::plain_arrays::ArrayKind;
use super::plan::EmitPlan;
use super::slice_types::SliceTypes;
use crate::core::{ParsedTemplate, RustTemplate, TemplateExpression};
use crate::types::{PassedCall, Type, TypedExpr, TypedExprKind, TypedProgram};

#[derive(Clone, Copy)]
pub(super) struct TemplateArrays<'a> {
    templates: CalledTemplates<'a>,
    types: SliceTypes<'a>,
}

impl<'a> TemplateArrays<'a> {
    const BORROWED_ARRAY_START: &'static str = "&[";

    pub(super) fn new(program: &'a TypedProgram, plan: &'a EmitPlan<'a>) -> Self {
        Self {
            templates: CalledTemplates::new(program, plan),
            types: SliceTypes::new(program),
        }
    }

    pub(super) fn of_cases(&self, value: &TypedExpr) -> Option<ArrayKind> {
        let slice = self.types.borrowed(&value.ty)?;
        let PassedCall { callee, arguments } = PassedCall::of(value)?;
        let holds_cases = !arguments.is_empty()
            && arguments.iter().all(|argument| {
                Self::is_case_without_fields(&argument.value)
                    && slice.parts() == [&argument.value.ty]
            });
        let length = holds_cases
            .then(|| self.templates.of(callee))
            .flatten()
            .and_then(|template| Self::array_length(&template.template))?;
        Some(ArrayKind::of_length(slice, length))
    }

    fn is_case_without_fields(value: &TypedExpr) -> bool {
        let has_no_type_parameter = value.ty.parts().is_empty();
        has_no_type_parameter
            && matches!(&value.kind, TypedExprKind::Variant(_, payloads, _) if payloads.is_empty())
    }

    pub(super) fn kinds(&self, value: &TypedExpr) -> Vec<ArrayKind> {
        let Some(template) = self.written_template(value) else {
            return Vec::new();
        };
        if !Self::is_constructor(&template.template) {
            return self.nested_kinds(&template.template, &value.ty);
        }
        self.types
            .borrowed(&value.ty)
            .zip(Self::array_length(&template.template))
            .map(|(slice, length)| ArrayKind::of_length(slice, length))
            .into_iter()
            .collect()
    }

    fn written_template(&self, value: &TypedExpr) -> Option<Rc<RustTemplate>> {
        match PassedCall::of(value) {
            Some(call) => self.templates.of(call.callee),
            None if value.ty.parameters().is_some() => None,
            None => self.templates.of(value),
        }
    }

    fn nested_kinds(&self, template: &str, ty: &Type) -> Vec<ArrayKind> {
        if template.contains(Self::BORROWED_ARRAY_START) {
            let slices = self.types.all_borrowed(ty).into_iter();
            slices.map(ArrayKind::of_any_length).collect()
        } else {
            Vec::new()
        }
    }

    pub(super) fn is_constructor(template: &str) -> bool {
        Self::parsed(template)
            .operation()
            .expression()
            .is_ok_and(Self::constructs)
    }

    fn constructs(expression: &TemplateExpression) -> bool {
        match expression.unwrapped() {
            TemplateExpression::Placeholder(_) => true,
            TemplateExpression::Tuple(parts) => {
                parts.iter().all(|part| part.placeholder().is_some())
            }
            _ => Self::argument_count(expression).is_some(),
        }
    }

    fn array_length(template: &str) -> Option<usize> {
        let parsed = Self::parsed(template);
        let operation = parsed.operation();
        Self::argument_count(operation.expression().ok()?)
    }

    fn argument_count(expression: &TemplateExpression) -> Option<usize> {
        let items = Self::borrowed_items(expression)?;
        let holds_its_arguments_in_order = items
            .iter()
            .enumerate()
            .all(|(position, item)| item.placeholder() == Some(position));
        holds_its_arguments_in_order.then_some(items.len())
    }

    fn parsed(template: &str) -> ParsedTemplate {
        ParsedTemplate::parse(template).expect("the expansion stage checked the template")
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
    use super::TemplateArrays;

    #[test]
    fn a_template_of_delimiters_around_its_arguments_is_a_constructor() {
        for template in ["{0}", "({0})", "({0}, {1})", "&[{0}, ({1})]", "&[]"] {
            assert!(TemplateArrays::is_constructor(template), "{template}");
        }
    }

    #[test]
    fn a_template_that_computes_nests_or_reorders_is_no_constructor() {
        for template in [
            "&{0}",
            "&mut [{0}]",
            "&[{0}, 1]",
            "&[{1}, {0}]",
            "&[{0}, {0}]",
            "({0}, 1)",
            "&[&[{0}]]",
            "[{0}]",
            "{0}({1})",
        ] {
            assert!(!TemplateArrays::is_constructor(template), "{template}");
        }
    }
}
