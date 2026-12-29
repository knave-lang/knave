use rustc_hash::FxHashSet;

use super::enclosed_forms::EnclosedForms;
use super::released_temporary::ReleasedTemporary;
use crate::emit::lift_placement::LiftPlacement;
use crate::types::TypedExpr;

#[derive(Default)]
pub struct FoundTemporaries {
    pub lifts: Vec<Box<dyn LiftPlacement>>,
    pub enclosed: EnclosedForms,
    pub meets_a_temporary: bool,
    lifted: FxHashSet<*const TypedExpr>,
}

impl FoundTemporaries {
    pub fn holds(&self, temporary: &TypedExpr) -> bool {
        self.lifted.contains(&std::ptr::from_ref(temporary))
    }

    pub fn need_no_second(&self, temporary: &TypedExpr, released: ReleasedTemporary) -> bool {
        self.holds(temporary) && !released.keeps_each_temporary()
    }

    pub fn hold(&mut self, temporary: &TypedExpr) {
        self.lifted.insert(std::ptr::from_ref(temporary));
    }
}
