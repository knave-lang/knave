use super::block_walk::BlockWalk;
use super::branches::Branches;
use super::declared_parts::DeclaredParts;
use super::expression_walk::ExpressionWalk;
use super::loan_place::LoanPlace;
use super::point_id::PointId;
use super::walked::Walked;
use crate::types::{SureArms, TypedArm, TypedBinder, TypedExpr, TypedMatch};

pub struct MatchWalk<'c, 'w> {
    walk: &'c mut dyn ExpressionWalk<'w>,
}

impl<'c, 'w> MatchWalk<'c, 'w> {
    pub fn new(walk: &'c mut dyn ExpressionWalk<'w>) -> Self {
        Self { walk }
    }

    pub fn walk(self, matched: &'w TypedMatch, at: PointId) -> Walked {
        match SureArms::from(self.walk.rules()).sole_of(matched) {
            Some(arm) => self.bound(&matched.value, arm, at),
            None => self.chosen(matched, at),
        }
    }

    fn bound(mut self, value: &'w TypedExpr, arm: &'w TypedArm, at: PointId) -> Walked {
        let start = self.walk.builder().scopes().start();
        let read = self.walk.expr(value, at);
        let bound = self.arm_start(value, arm, &read);
        let end = BlockWalk::new(self.walk).binding_end(start, value, bound);
        (BlockWalk::new(self.walk).declaring(&Self::owned_binders(value, arm)))
            .arm(start, &arm.body, end)
    }

    fn chosen(mut self, matched: &'w TypedMatch, at: PointId) -> Walked {
        let value = self.walk.expr(&matched.value, at);
        let arms: Vec<Walked> = (matched.arms.iter())
            .map(|arm| self.arm(&matched.value, arm, &value))
            .collect();
        Branches(arms).joined(self.walk.builder())
    }

    fn arm(&mut self, value: &'w TypedExpr, arm: &'w TypedArm, read: &Walked) -> Walked {
        let bound = self.arm_start(value, arm, read);
        let start = self.walk.builder().scopes().start();
        (BlockWalk::new(self.walk).declaring(&Self::owned_binders(value, arm)))
            .arm(start, &arm.body, bound)
    }

    fn arm_start(&mut self, value: &'w TypedExpr, arm: &'w TypedArm, read: &Walked) -> PointId {
        let bound = self.walk.builder().join(&[read.end]);
        if let Some(place) = self.moved_by(arm, value) {
            (self.walk.builder().lender(bound)).move_out(place, value.span);
        }
        let stored = self.walk.rules().stored_references();
        let declared = DeclaredParts::from(self.walk.rules());
        for (binder, moves) in declared.bound_by(&arm.pattern, &value.ty) {
            let held = stored.held_by_part(&binder.ty, &value.ty, &read.held);
            let held = held.into_owned().moved(&moves);
            self.walk.builder().define(bound, binder, &held);
        }
        bound
    }

    fn moved_by(&self, arm: &TypedArm, value: &TypedExpr) -> Option<LoanPlace> {
        let takes_a_value =
            (arm.pattern.binders().into_iter()).any(|binder| self.walk.rules().moves(&binder.ty));
        LoanPlace::of(value).filter(|_| takes_a_value)
    }

    fn owned_binders(value: &TypedExpr, arm: &'w TypedArm) -> Vec<&'w TypedBinder> {
        if value.ty.is_reference() {
            Vec::new()
        } else {
            arm.pattern.binders()
        }
    }
}
