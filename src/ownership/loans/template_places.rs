use crate::core::{ParsedTemplate, TemplateExpression, UnaryOperator};
use crate::types::{DefinitionTable, PassedCall, TypedExpr};

pub struct TemplatePlaces<'p> {
    definitions: &'p DefinitionTable<'p>,
}

impl<'p> TemplatePlaces<'p> {
    pub fn new(definitions: &'p DefinitionTable<'p>) -> Self {
        Self { definitions }
    }

    pub fn are_named_by(&self, value: &TypedExpr) -> bool {
        self.writes(value, Self::is_place)
    }

    pub fn are_lent_by(&self, value: &TypedExpr) -> bool {
        self.writes(value, |expression| {
            matches!(
                expression.unwrapped(),
                TemplateExpression::Reference { value, .. } if Self::is_place(value)
            )
        })
    }

    fn writes(
        &self,
        value: &TypedExpr,
        is_wanted: impl Fn(&TemplateExpression<'_>) -> bool,
    ) -> bool {
        let mut is_written = false;
        if let Some(call) = PassedCall::of(value) {
            self.for_each_expression(call, |expression| is_written |= is_wanted(expression));
        }
        is_written
    }

    pub fn for_each_expression(
        &self,
        call: PassedCall<'_>,
        mut visit: impl FnMut(&TemplateExpression<'_>),
    ) {
        let template = self.definitions.called_template(call.callee);
        for text in template.iter().flat_map(|template| template.texts()) {
            if let Ok(parsed) = ParsedTemplate::parse(text)
                && let Ok(expression) = parsed.operation().expression()
            {
                visit(expression);
            }
        }
    }

    fn is_place(expression: &TemplateExpression<'_>) -> bool {
        matches!(
            expression.unwrapped(),
            TemplateExpression::Field(_)
                | TemplateExpression::Index(..)
                | TemplateExpression::Unary(UnaryOperator::Dereference, _)
        )
    }
}
