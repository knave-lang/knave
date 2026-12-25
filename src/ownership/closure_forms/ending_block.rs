use super::bound_local::BoundLocal;
use crate::core::BindingId;
use crate::types::{TypedArm, TypedExpr};

#[derive(Clone, Copy)]
pub(super) enum EndingBlock<'e> {
    Value(&'e TypedExpr),
    Arm(&'e TypedArm),
}

impl<'e> EndingBlock<'e> {
    pub(super) fn result(self) -> Option<&'e TypedExpr> {
        match self {
            Self::Value(value) => Some(value),
            Self::Arm(arm) => arm.body.tail(),
        }
    }

    pub(super) fn ends(self, local: BindingId) -> bool {
        self.binds_in_its_pattern(local) || self.binds_in_its_body(local)
    }

    fn binds_in_its_pattern(self, local: BindingId) -> bool {
        match self {
            Self::Value(_) => false,
            Self::Arm(arm) => BoundLocal::new(local).is_among(arm.pattern.binders()),
        }
    }

    pub(super) fn binds_in_its_body(self, local: BindingId) -> bool {
        let local = BoundLocal::new(local);
        match self {
            Self::Value(value) => local.is_bound_in(value),
            Self::Arm(arm) => local.is_bound_in_block(&arm.body),
        }
    }
}
