use super::kept_binder::KeptBinder;
use super::kept_lender::KeptLender;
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
        lifts_something.then(|| Self::new(binders, lifts))
    }

    fn new(mut binders: Vec<KeptBinder>, lifts: Vec<Box<dyn LiftPlacement>>) -> Self {
        let lenders: Vec<_> = (binders.iter_mut())
            .flat_map(KeptBinder::take_lenders)
            .collect();
        let mut plan = Self { binders, lifts };
        for lender in lenders {
            plan.lift(lender);
        }
        plan
    }

    fn lift(&mut self, lender: Box<dyn LiftPlacement>) {
        let position = lender.position();
        if self.lifts.iter().any(|lift| lift.position() == position) {
            return;
        }
        let next = (self.lifts.iter())
            .position(|lift| position.is_evaluated_before(lift.position()))
            .unwrap_or(self.lifts.len());
        self.lifts.insert(next, Box::new(KeptLender::new(lender)));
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
