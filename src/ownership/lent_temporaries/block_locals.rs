use super::lifted_lets::LiftedLets;
use crate::ownership::bound_locals::{BoundLocal, BoundLocals};
use crate::types::TypedExpr;

pub(super) struct BlockLocals<'b, 'p, 'e> {
    bound: BoundLocals<'b, 'p, 'e>,
    lifted: LiftedLets,
}

impl<'b, 'p, 'e> BlockLocals<'b, 'p, 'e> {
    pub(super) fn lifting(self, lifted: LiftedLets) -> Self {
        Self { lifted, ..self }
    }

    pub(super) fn bound(&self) -> &BoundLocals<'b, 'p, 'e> {
        &self.bound
    }

    pub(super) fn owner(&self, local: &TypedExpr) -> Option<&'e TypedExpr> {
        (self.bound.owner(local)).filter(|_| !self.lifted.include(local))
    }

    pub(super) fn reference_let(&self, local: &TypedExpr) -> Option<&'e TypedExpr> {
        self.value_of(local).filter(|_| local.ty.is_reference())
    }

    pub(super) fn value_of(&self, local: &TypedExpr) -> Option<&'e TypedExpr> {
        match self.bound.of(local) {
            Some(BoundLocal::Value(value)) => Some(value),
            _ => None,
        }
    }
}

impl<'b, 'p, 'e> From<BoundLocals<'b, 'p, 'e>> for BlockLocals<'b, 'p, 'e> {
    fn from(bound: BoundLocals<'b, 'p, 'e>) -> Self {
        Self {
            bound,
            lifted: LiftedLets::default(),
        }
    }
}
