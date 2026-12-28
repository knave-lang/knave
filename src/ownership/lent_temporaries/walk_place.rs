use super::drop_point::DropPoint;
use super::stored_views::StoredViews;
use crate::ownership::bound_locals::{BoundLocal, BoundLocals};
use crate::types::{TypedExpr, TypedExprKind, TypedProgram};

#[derive(Clone, Copy)]
pub(super) enum WalkPlace<'w, 'b, 'p, 'e> {
    CallWith {
        bound: &'w BoundLocals<'b, 'p, 'e>,
        argument_locals: &'w BoundLocals<'b, 'p, 'e>,
    },
    DropPoint(&'w DropPoint<'b, 'p, 'e>),
}

impl<'w, 'b, 'p, 'e> WalkPlace<'w, 'b, 'p, 'e> {
    pub(super) fn bound(self) -> &'w BoundLocals<'b, 'p, 'e> {
        match self {
            Self::CallWith { bound, .. } => bound,
            Self::DropPoint(point) => point.locals().bound(),
        }
    }

    pub(super) fn is_a_drop_point(self) -> bool {
        matches!(self, Self::DropPoint(_))
    }

    pub(super) fn drops_all_that_it_encloses(self) -> bool {
        matches!(self, Self::DropPoint(point) if point.drops_all_that_it_encloses())
    }

    pub(super) fn followed(
        self,
        value: &TypedExpr,
        program: &TypedProgram,
    ) -> Option<BoundLocal<'e>> {
        Some(match self.bound().of(value)? {
            BoundLocal::LoopBinder(looped) if !program.type_holds_borrow(&looped.binder.ty) => {
                BoundLocal::Unresolved
            }
            BoundLocal::Untraced(taken) if !self.may_leave_a_pattern_on(taken.matched()) => {
                BoundLocal::Unresolved
            }
            bound => bound,
        })
    }

    fn may_leave_a_pattern_on(self, matched: &TypedExpr) -> bool {
        let is_dereferenced = matches!(matched.kind, TypedExprKind::Deref(_));
        (self.is_a_drop_point() || is_dereferenced) && !StoredViews::are_in(&matched.ty)
    }

    pub(super) fn drops(self, temporary: &TypedExpr) -> bool {
        match self {
            Self::CallWith { .. } => true,
            Self::DropPoint(point) => point.drops(temporary),
        }
    }
}
