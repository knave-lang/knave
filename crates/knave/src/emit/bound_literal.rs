use super::type_context::TypeContext;
use crate::types::TypedExpr;
use crate::types::owners::LetBlockLiteral;

pub(super) struct BoundLiteral;

impl BoundLiteral {
    pub(super) fn of(expr: &TypedExpr) -> Option<&TypedExpr> {
        LetBlockLiteral::of(expr)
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
