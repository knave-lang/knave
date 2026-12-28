use super::lifted_lets::LiftedLets;
use crate::ownership::bound_locals::{BoundLocal, BoundLocals};
use crate::types::{TypedExpr, TypedPattern};

pub(super) struct BlockLocals<'b, 'p, 'e> {
    bound: BoundLocals<'b, 'p, 'e>,
    lifted: LiftedLets,
    arm: Option<ArmHead<'e>>,
}

pub(super) struct ArmHead<'e> {
    pub pattern: &'e TypedPattern,
    pub matched: &'e TypedExpr,
}

impl<'b, 'p, 'e> BlockLocals<'b, 'p, 'e> {
    pub(super) fn lifting(self, lifted: LiftedLets) -> Self {
        Self { lifted, ..self }
    }

    pub(super) fn in_the_arm(self, head: ArmHead<'e>) -> Self {
        Self {
            arm: Some(head),
            ..self
        }
    }

    pub(super) fn bound(&self) -> &BoundLocals<'b, 'p, 'e> {
        &self.bound
    }

    pub(super) fn owner(&self, local: &TypedExpr) -> Option<&'e TypedExpr> {
        (self.bound.owner(local)).filter(|_| !self.lifted.include(local))
    }

    pub(super) fn reference_let(&self, local: &TypedExpr) -> Option<&'e TypedExpr> {
        match self.bound.of(local) {
            Some(BoundLocal::Value(value))
                if local.ty.is_reference() && !self.lifted.include(local) =>
            {
                Some(value)
            }
            _ => None,
        }
    }

    pub(super) fn taken_by_binder(&self, binder: &TypedExpr) -> Option<&'e TypedExpr> {
        if let Some(BoundLocal::LoopBinder(..)) = self.bound.of(binder) {
            return None;
        }
        (self.bound.taken_by_binder(binder)).or_else(|| self.taken_by_the_arm(binder))
    }

    fn taken_by_the_arm(&self, binder: &TypedExpr) -> Option<&'e TypedExpr> {
        let head = self.arm.as_ref()?;
        let root = binder.place_root()?;
        (head.pattern.binders().into_iter())
            .any(|bound| bound.binding == root)
            .then_some(head.matched)
    }
}

impl<'b, 'p, 'e> From<BoundLocals<'b, 'p, 'e>> for BlockLocals<'b, 'p, 'e> {
    fn from(bound: BoundLocals<'b, 'p, 'e>) -> Self {
        Self {
            bound,
            lifted: LiftedLets::default(),
            arm: None,
        }
    }
}
