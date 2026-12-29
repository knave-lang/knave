use crate::types::{Type, TypedExpr, TypedExprKind, TypedStructExpr};

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum StoredViews {
    Lent,
    CopiedOut,
}

impl StoredViews {
    pub(super) fn read_from(self, holder: &TypedExpr) -> Self {
        match holder.kind {
            TypedExprKind::Deref(_) | TypedExprKind::Struct(TypedStructExpr::Field(..)) => {
                Self::CopiedOut
            }
            _ => self,
        }
    }

    pub(super) fn are_copied_out_of(self, holder: &Type) -> bool {
        matches!(self, Self::CopiedOut) && Self::are_in(holder)
    }

    pub(super) fn are_in(holder: &Type) -> bool {
        matches!(holder.innermost_referent(), Type::Named(_, items) if items.iter().any(Type::is_held_as_view))
    }
}
