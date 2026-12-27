use super::lift_placement::LiftPlacement;
use super::lifted_temporaries::LiftedTemporaries;
use super::lifted_temporary::LiftedTemporary;
use super::tree_position::TreePosition;
use crate::types::TypedExpr;
use crate::types::owners::TemporaryScope;

pub struct KeptLender {
    placement: Box<dyn LiftPlacement>,
}

impl KeptLender {
    pub fn new(placement: Box<dyn LiftPlacement>) -> Self {
        Self { placement }
    }
}

impl LiftPlacement for KeptLender {
    fn inner_scope(&self) -> TemporaryScope {
        self.placement.inner_scope()
    }

    fn position(&self) -> &TreePosition {
        self.placement.position()
    }

    fn take(&self, root: &mut TypedExpr, name: String) -> LiftedTemporary {
        self.placement.take(root, name)
    }

    fn place(&self, temporary: LiftedTemporary, temporaries: &mut LiftedTemporaries) {
        temporaries.declare_for_a_kept_binder(temporary);
    }
}
