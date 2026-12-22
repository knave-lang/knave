use crate::source::Span;
use crate::types::{Type, TypedExpr};

#[derive(Clone, PartialEq, Eq, Hash)]
pub(super) struct WrittenValue {
    span: Span,
    ty: Type,
}

impl WrittenValue {
    pub(super) fn of(value: &TypedExpr) -> Self {
        Self {
            span: value.span,
            ty: value.ty.clone(),
        }
    }
}
