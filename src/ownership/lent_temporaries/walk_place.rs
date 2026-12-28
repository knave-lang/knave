use super::drop_point::DropPoint;
use super::stored_views::StoredViews;
use crate::ownership::bound_locals::BoundLocals;
use crate::types::{TypedExpr, TypedExprKind};

#[derive(Clone, Copy)]
pub(super) enum WalkPlace<'w, 'b, 'p, 'e> {
    CallWith(&'w BoundLocals<'b, 'p, 'e>),
    DropPoint(&'w DropPoint<'b, 'p, 'e>),
    UnwrittenReferences,
}

impl WalkPlace<'_, '_, '_, '_> {
    pub(super) fn is_a_drop_point(self) -> bool {
        matches!(self, Self::DropPoint(_))
    }

    pub(super) fn has_drop_points(self) -> bool {
        matches!(self, Self::CallWith(_))
    }

    pub(super) fn looks_for_an_unwritten_reference(self) -> bool {
        matches!(self, Self::UnwrittenReferences)
    }

    pub(super) fn may_leave_a_pattern_on(self, matched: &TypedExpr) -> bool {
        let is_dereferenced = matches!(matched.kind, TypedExprKind::Deref(_));
        (self.is_a_drop_point() || is_dereferenced) && !StoredViews::are_in(&matched.ty)
    }

    pub(super) fn drops(self, temporary: &TypedExpr) -> bool {
        match self {
            Self::CallWith(_) => true,
            Self::DropPoint(point) => point.drops(temporary),
            Self::UnwrittenReferences => false,
        }
    }
}
