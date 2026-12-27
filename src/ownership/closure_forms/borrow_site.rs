use std::hash::{Hash, Hasher};
use std::ptr;

use crate::core::BindingId;
use crate::types::TypedExpr;

#[derive(Clone, Copy)]
pub(super) enum BorrowSite<'e> {
    Local(BindingId),
    Value(&'e TypedExpr),
}

impl PartialEq for BorrowSite<'_> {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Local(local), Self::Local(other)) => local == other,
            (Self::Value(value), Self::Value(other)) => ptr::eq(*value, *other),
            _ => false,
        }
    }
}

impl Eq for BorrowSite<'_> {}

impl Hash for BorrowSite<'_> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        match self {
            Self::Local(local) => local.hash(state),
            Self::Value(value) => ptr::hash(*value, state),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::Literal;
    use crate::source::{SourceId, Span};
    use crate::types::{Type, TypedExprKind, TypedLeaf};

    #[test]
    fn equal_expressions_are_distinct_sites() {
        let [first, second] = [(); 2].map(|()| TypedExpr {
            kind: TypedExprKind::Leaf(TypedLeaf::Literal(Literal::Bool(true))),
            ty: Type::bool(),
            span: Span::new(SourceId::new(0), 0..1),
        });
        assert!(BorrowSite::Value(&first) == BorrowSite::Value(&first));
        assert!(BorrowSite::Value(&first) != BorrowSite::Value(&second));
    }
}
