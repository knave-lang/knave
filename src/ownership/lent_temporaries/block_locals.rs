use super::lifted_lets::LiftedLets;
use super::region_locals::RegionLocals;
use crate::ownership::bound_locals::{BoundLocal, BoundLocals};
use crate::types::TypedExpr;

pub(super) struct BlockLocals<'b, 'p, 'e> {
    region: RegionLocals<'b, 'p, 'e>,
    lifted: LiftedLets,
}

impl<'b, 'p, 'e> BlockLocals<'b, 'p, 'e> {
    pub(super) fn new(region: RegionLocals<'b, 'p, 'e>, lifted: LiftedLets) -> Self {
        Self { region, lifted }
    }

    pub(super) fn lift_no_let(&self) -> bool {
        self.lifted.is_empty()
    }

    pub(super) fn bound(&self) -> &BoundLocals<'b, 'p, 'e> {
        self.region.bound()
    }

    pub(super) fn owner(&self, local: &TypedExpr) -> Option<&'e TypedExpr> {
        (self.bound().owner(local)).filter(|_| !self.lifted.include(local))
    }

    pub(super) fn reference_let(&self, local: &TypedExpr) -> Option<&'e TypedExpr> {
        self.value_of(local).filter(|_| local.ty.is_reference())
    }

    pub(super) fn value_of(&self, local: &TypedExpr) -> Option<&'e TypedExpr> {
        match self.bound().of(local) {
            Some(BoundLocal::Value(value)) => Some(value),
            _ => None,
        }
    }
}
