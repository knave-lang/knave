use super::drop_point::DropPoint;
use crate::ownership::bound_locals::BoundLocals;
use crate::types::TypedExpr;

#[derive(Clone, Copy)]
pub(super) enum WalkPlace<'w, 'b, 'p, 'e> {
    CallWith(&'w BoundLocals<'b, 'p, 'e>),
    DropPoint(&'w DropPoint<'b, 'p, 'e>),
}

impl WalkPlace<'_, '_, '_, '_> {
    pub(super) fn is_a_drop_point(self) -> bool {
        matches!(self, Self::DropPoint(_))
    }

    pub(super) fn drops(self, temporary: &TypedExpr) -> bool {
        match self {
            Self::CallWith(_) => true,
            Self::DropPoint(point) => point.drops(temporary),
        }
    }
}
