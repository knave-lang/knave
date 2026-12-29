use std::ptr;

use super::bound_local::BoundLocal;
use crate::core::BindingId;
use crate::types::{TypedArm, TypedExpr, TypedLambda};

#[derive(Clone, Copy)]
pub(super) enum EndingBlock<'e> {
    Value(&'e TypedExpr),
    Arm(&'e TypedArm),
    KeptValue(&'e TypedExpr),
    KeptArm(&'e TypedArm),
    Turn(&'e TypedLambda, &'e TypedExpr),
    Definition(&'e TypedExpr),
}

impl<'e> EndingBlock<'e> {
    pub(super) fn result(self) -> Option<&'e TypedExpr> {
        match self {
            Self::Value(value)
            | Self::KeptValue(value)
            | Self::Turn(_, value)
            | Self::Definition(value) => Some(value),
            Self::Arm(arm) | Self::KeptArm(arm) => arm.body.tail(),
        }
    }

    pub(super) fn results_in(self, value: &TypedExpr) -> bool {
        self.result().is_some_and(|result| ptr::eq(result, value))
    }

    pub(super) fn ends_temporaries(self) -> bool {
        matches!(
            self,
            Self::Value(_) | Self::Arm(_) | Self::Turn(..) | Self::Definition(_)
        )
    }

    pub(super) fn ends(self, local: BindingId) -> bool {
        self.binds_before_its_body(local) || self.binds_in_its_body(local)
    }

    fn binds_before_its_body(self, local: BindingId) -> bool {
        let local = BoundLocal::new(local);
        match self {
            Self::Value(_) | Self::KeptValue(_) | Self::Definition(_) => false,
            Self::Arm(arm) | Self::KeptArm(arm) => local.is_among(arm.pattern.binders()),
            Self::Turn(function, _) => local.is_among(&function.params),
        }
    }

    pub(super) fn binds_in_its_body(self, local: BindingId) -> bool {
        let local = BoundLocal::new(local);
        match self {
            Self::Value(value) | Self::KeptValue(value) => local.is_bound_in(value),
            Self::Arm(arm) | Self::KeptArm(arm) => local.is_bound_in_block(&arm.body),
            Self::Turn(function, _) => local.is_bound_in_block(&function.body),
            Self::Definition(_) => true,
        }
    }
}
