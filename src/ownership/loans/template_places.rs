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
        PassedCall::of(value)
            .and_then(|call| self.definitions.called_template(call.callee))
            .is_some_and(|template| {
                (template.texts()).any(|text| {
                    ParsedTemplate::parse(text)
                        .is_ok_and(|parsed| (parsed.operation().expression()).is_ok_and(&is_wanted))
                })
            })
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
