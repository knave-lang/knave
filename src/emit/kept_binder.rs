use super::lifted_declaration::LiftedDeclaration;
use super::lifted_temporary::LiftedTemporary;
use super::tree_position::TreePosition;
use crate::types::TypedBinder;

pub struct KeptBinder {
    binder: TypedBinder,
    bound_after: TreePosition,
}

impl KeptBinder {
    pub fn new(binder: TypedBinder, bound_after: TreePosition) -> Self {
        Self {
            binder,
            bound_after,
        }
    }

    pub fn is_bound_before(&self, owner: &TreePosition) -> bool {
        self.bound_after.is_evaluated_before(owner)
    }

    pub fn declared(self) -> LiftedTemporary {
        LiftedTemporary::declared(LiftedDeclaration::KeptBinder(self.binder))
    }
}
