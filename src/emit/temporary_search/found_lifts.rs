use rustc_hash::FxHashSet;

use crate::emit::lift_placement::LiftPlacement;
use crate::types::TypedExpr;

#[derive(Default)]
pub struct FoundLifts {
    temporaries: FxHashSet<*const TypedExpr>,
    placements: Vec<Box<dyn LiftPlacement>>,
}

impl FoundLifts {
    pub fn add_temporary(&mut self, temporary: &TypedExpr) {
        self.temporaries.insert(std::ptr::from_ref(temporary));
    }

    pub fn place(&mut self, placement: Box<dyn LiftPlacement>) {
        self.placements.push(placement);
    }

    pub fn contain(&self, temporary: &TypedExpr) -> bool {
        self.temporaries.contains(&std::ptr::from_ref(temporary))
    }

    pub fn into_placements(self) -> Vec<Box<dyn LiftPlacement>> {
        self.placements
    }
}
