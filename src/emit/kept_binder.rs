use super::lift_placement::LiftPlacement;
use super::lifted_temporary::LiftedTemporary;
use super::tree_position::TreePosition;
use crate::types::TypedBinder;

pub struct KeptBinder {
    binder: TypedBinder,
    bound_after: TreePosition,
    lenders: Vec<Box<dyn LiftPlacement>>,
}

impl KeptBinder {
    pub fn new(binder: TypedBinder, bound_after: TreePosition) -> Self {
        Self {
            binder,
            bound_after,
            lenders: Vec::new(),
        }
    }

    pub fn borrowing_from(self, lenders: Vec<Box<dyn LiftPlacement>>) -> Self {
        Self { lenders, ..self }
    }

    pub fn take_lenders(&mut self) -> Vec<Box<dyn LiftPlacement>> {
        std::mem::take(&mut self.lenders)
    }

    pub fn is_bound_before(&self, owner: &TreePosition) -> bool {
        self.bound_after.is_evaluated_before(owner)
    }

    pub fn declared(self) -> LiftedTemporary {
        LiftedTemporary::kept_binder(self.binder)
    }
}
