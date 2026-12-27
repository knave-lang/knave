use crate::types::{BoundLiteral, TypedExpr};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum TypeContext {
    Known,
    Unknown,
}

impl TypeContext {
    pub(super) fn of_template_argument(self, value: &TypedExpr) -> Self {
        match BoundLiteral::of(value) {
            Some(_) => Self::Unknown,
            None => self,
        }
    }
}
