use crate::core::{OperatorShape, ParsedTemplate};
use crate::types::{ClauseChoice, PassedCall, TypedExpr, TypedExprKind, WrittenBorrows};

pub struct CancelledNegation;

impl CancelledNegation {
    pub fn written_value<'e>(value: &'e TypedExpr, clauses: &ClauseChoice<'_>) -> &'e TypedExpr {
        let written = Self::written_alone(value, clauses);
        Self::operand_left_by(written, clauses)
            .map_or(written, |operand| Self::written_value(operand, clauses))
    }

    pub fn operand_left_by<'e>(
        value: &'e TypedExpr,
        clauses: &ClauseChoice<'_>,
    ) -> Option<&'e TypedExpr> {
        let negated = Self::written_alone(Self::negated_by(value, clauses)?, clauses);
        let operand = Self::negated_by(negated, clauses)?;
        Some(Self::written_alone(operand, clauses))
    }

    fn negated_by<'e>(value: &'e TypedExpr, clauses: &ClauseChoice<'_>) -> Option<&'e TypedExpr> {
        let PassedCall { callee, arguments } = PassedCall::of(value)?;
        let [argument] = arguments else {
            return None;
        };
        (clauses.read_selected_template(callee, false, Self::negates)).then_some(&argument.value)
    }

    fn written_alone<'e>(value: &'e TypedExpr, clauses: &ClauseChoice<'_>) -> &'e TypedExpr {
        let value = WrittenBorrows::without_dereferenced(value);
        let TypedExprKind::Call(callee, arguments) = &value.kind else {
            return value;
        };
        (clauses.read_selected_template(callee, None, Self::sole_placeholder))
            .and_then(|position| arguments.get(position))
            .map_or(value, |argument| {
                Self::written_alone(&argument.value, clauses)
            })
    }

    fn sole_placeholder(template: &ParsedTemplate) -> Option<usize> {
        let operation = template.operation();
        operation.expression().ok()?.placeholder()
    }

    pub fn negates(template: &ParsedTemplate) -> bool {
        template.operation().shape() == Some(OperatorShape::LogicalNot)
    }
}
