use super::expression_walk::ExpressionWalk;
use super::holdings::Holdings;
use super::loan_place::LoanPlace;
use super::point_id::PointId;
use super::walked::Walked;
use crate::types::{TypedArm, TypedControl, TypedExpr, TypedMatch};

pub struct ControlWalk<'c, 'w> {
    walk: &'c mut dyn ExpressionWalk<'w>,
}

impl<'c, 'w> ControlWalk<'c, 'w> {
    pub fn new(walk: &'c mut dyn ExpressionWalk<'w>) -> Self {
        Self { walk }
    }

    pub fn walk(mut self, control: &'w TypedControl, at: PointId) -> Walked {
        match control {
            TypedControl::Block(block) => self.walk.block(block, at),
            TypedControl::If(condition, then, otherwise) => {
                let decided = self.walk.expr(condition, at);
                let branches = [
                    self.walk.expr(then, decided.end),
                    self.walk.expr(otherwise, decided.end),
                ];
                self.joined(branches)
            }
            TypedControl::Match(matched) => self.matched(matched, at),
        }
    }

    fn matched(&mut self, matched: &'w TypedMatch, at: PointId) -> Walked {
        let value = self.walk.expr(&matched.value, at);
        let arms: Vec<Walked> = matched
            .arms
            .iter()
            .map(|arm| self.arm(arm, &matched.value, &value))
            .collect();
        self.joined(arms)
    }

    fn arm(&mut self, arm: &'w TypedArm, scrutinee: &'w TypedExpr, value: &Walked) -> Walked {
        let bound = self.bound(arm, scrutinee, value);
        self.walk.block(&arm.body, bound)
    }

    fn bound(&mut self, arm: &'w TypedArm, scrutinee: &'w TypedExpr, value: &Walked) -> PointId {
        let stored = self.walk.rules().stored_references();
        let bound = self.walk.builder().join(&[value.end]);
        if let Some(place) = self.moved_by(arm, scrutinee) {
            self.walk
                .builder()
                .lender(bound)
                .move_out(place, scrutinee.span);
        }
        for binder in arm.pattern.binders() {
            let held = stored.held_by_part(&binder.ty, &scrutinee.ty, &value.held);
            self.walk.builder().define(bound, binder, &held);
        }
        bound
    }

    fn moved_by(&self, arm: &'w TypedArm, scrutinee: &'w TypedExpr) -> Option<LoanPlace> {
        let takes_a_value = arm
            .pattern
            .binders()
            .into_iter()
            .any(|binder| self.walk.rules().moves(&binder.ty));
        LoanPlace::of(scrutinee).filter(|_| takes_a_value)
    }

    fn joined(&mut self, branches: impl IntoIterator<Item = Walked>) -> Walked {
        let (ends, held): (Vec<PointId>, Vec<Holdings>) = branches
            .into_iter()
            .map(|branch| (branch.end, branch.held))
            .unzip();
        let joined = self.walk.builder().join(&ends);
        Walked::holding(
            joined,
            held.into_iter().fold(Holdings::default(), Holdings::merged),
        )
    }
}
