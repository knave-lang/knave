use super::kept_binder::KeptBinder;
use super::lift_placement::LiftPlacement;
use super::lifted_temporaries::LiftedTemporaries;
use crate::types::TypedExpr;

pub struct LiftPlan {
    binders: Vec<KeptBinder>,
    lifts: Vec<Box<dyn LiftPlacement>>,
}

impl LiftPlan {
    const OWNER: &'static str = "owner";

    pub fn of(binders: Vec<KeptBinder>, lifts: Vec<Box<dyn LiftPlacement>>) -> Option<Self> {
        let lifts_something = !binders.is_empty() || !lifts.is_empty();
        lifts_something.then_some(Self { binders, lifts })
    }

    pub fn take(
        self,
        root: &mut TypedExpr,
        names: &mut dyn FnMut(&str) -> String,
        temporaries: &mut LiftedTemporaries,
    ) {
        let mut binders = self.binders.into_iter().peekable();
        for lift in &self.lifts {
            let earlier = |binder: &KeptBinder| binder.is_bound_before(lift.position());
            while let Some(binder) = binders.next_if(earlier) {
                temporaries.declare_for_a_kept_binder(binder.declared());
            }
            lift.place(lift.take(root, names(Self::OWNER)), temporaries);
        }
        for binder in binders {
            temporaries.declare_for_a_kept_binder(binder.declared());
        }
    }
}
