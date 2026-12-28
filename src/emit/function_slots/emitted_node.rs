use crate::source::Span;
use crate::types::TypedExpr;

#[derive(PartialEq, Eq, Hash)]
pub(super) struct EmittedNode {
    address: *const TypedExpr,
    span: Span,
}

impl EmittedNode {
    pub(super) fn of(node: &TypedExpr) -> Self {
        Self {
            address: node,
            span: node.span,
        }
    }
}
