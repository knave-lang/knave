use std::ptr;

use super::bound_local::BoundLocal;
use crate::core::BindingId;
use crate::types::{TypedArm, TypedExpr};

#[derive(Clone, Copy)]
pub(super) enum EndingBlock<'e> {
    Value(&'e TypedExpr),
    Arm(&'e TypedArm),
    KeptValue(&'e TypedExpr),
    KeptArm(&'e TypedArm),
}

impl<'e> EndingBlock<'e> {
    pub(super) fn result(self) -> Option<&'e TypedExpr> {
        match self {
            Self::Value(value) | Self::KeptValue(value) => Some(value),
            Self::Arm(arm) | Self::KeptArm(arm) => arm.body.tail(),
        }
    }

    pub(super) fn results_in(self, value: &TypedExpr) -> bool {
        self.result().is_some_and(|result| ptr::eq(result, value))
    }

    pub(super) fn ends_temporaries(self) -> bool {
        matches!(self, Self::Value(_) | Self::Arm(_))
    }

    pub(super) fn ends(self, local: BindingId) -> bool {
        self.binds_in_its_pattern(local) || self.binds_in_its_body(local)
    }

    fn binds_in_its_pattern(self, local: BindingId) -> bool {
        match self {
            Self::Value(_) | Self::KeptValue(_) => false,
            Self::Arm(arm) | Self::KeptArm(arm) => {
                BoundLocal::new(local).is_among(arm.pattern.binders())
            }
        }
    }

    pub(super) fn binds_in_its_body(self, local: BindingId) -> bool {
        let local = BoundLocal::new(local);
        match self {
            Self::Value(value) | Self::KeptValue(value) => local.is_bound_in(value),
            Self::Arm(arm) | Self::KeptArm(arm) => local.is_bound_in_block(&arm.body),
        }
    }
}
