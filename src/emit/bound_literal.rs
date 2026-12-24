use super::type_context::TypeContext;
use crate::types::{TypedArgument, TypedExpr, TypedExprKind, TypedLeaf};

pub(super) struct BoundLiteral;

impl BoundLiteral {
    pub(super) fn of(expr: &TypedExpr) -> Option<&TypedExpr> {
        expr.let_block_value()
            .filter(|value| matches!(value.kind, TypedExprKind::Leaf(TypedLeaf::Literal(_))))
    }

    pub(super) fn shared_argument_context(arguments: &[TypedArgument]) -> TypeContext {
        let all_literals = arguments.iter().all(|argument| {
            matches!(
                argument.value.kind,
                TypedExprKind::Leaf(TypedLeaf::Literal(_))
            )
        });
        if all_literals {
            TypeContext::Unknown
        } else {
            TypeContext::Known
        }
    }

    pub(super) fn template_argument_context(
        value: &TypedExpr,
        context: TypeContext,
    ) -> TypeContext {
        if Self::of(value).is_some() {
            TypeContext::Unknown
        } else {
            context
        }
    }
}
