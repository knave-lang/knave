use super::block_walk::BlockWalk;
use super::drop_scopes::{DropScopes, LeftValue};
use super::expression_walk::ExpressionWalk;
use super::extended_temporaries::ExtendedTemporaries;
use super::holdings::Holdings;
use super::loan_place::LoanPlace;
use super::point_id::PointId;
use super::scope_form::ScopeForm;
use super::scope_notes::ScopeNote;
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
                let decided = self.alone(condition, at);
                let branches = [
                    self.alone(then, decided.end),
                    self.alone(otherwise, decided.end),
                ];
                self.joined(branches)
            }
            TypedControl::Match(matched) => self.matched(matched, at),
        }
    }

    fn alone(&mut self, value: &'w TypedExpr, at: PointId) -> Walked {
        self.scopes().enter(ScopeForm::Operand);
        let walked = self.walk.expr(value, at);
        self.scopes().leave(&walked, LeftValue::Of(value));
        walked
    }

    fn matched(&mut self, matched: &'w TypedMatch, at: PointId) -> Walked {
        if self.walk.rules().drops().binds_apart(matched) {
            return self.bound_apart(matched, at);
        }
        let value = self.unlifted(&matched.value, at);
        let arms: Vec<Walked> = matched
            .arms
            .iter()
            .map(|arm| self.arm(arm, matched, &value))
            .collect();
        self.joined(arms)
    }

    fn arm(&mut self, arm: &'w TypedArm, matched: &'w TypedMatch, value: &Walked) -> Walked {
        self.enter_arm(arm);
        let bound = self.bound(arm, &matched.value, value);
        let walked = BlockWalk::new(self.walk).statement_or_items(&arm.body, bound);
        self.scopes().leave(&walked, LeftValue::OfArm(arm, matched));
        walked
    }

    fn unlifted(&mut self, value: &'w TypedExpr, at: PointId) -> Walked {
        BlockWalk::new(self.walk).unlifted(value, at)
    }

    fn enter_arm(&mut self, arm: &'w TypedArm) {
        let form = ScopeForm::of_block(&arm.body, self.walk.rules());
        self.scopes().enter(form);
    }

    fn bound_apart(&mut self, matched: &'w TypedMatch, at: PointId) -> Walked {
        let arm = &matched.arms[0];
        self.enter_arm(arm);
        let extended = ExtendedTemporaries::of(&matched.value, self.walk.rules());
        self.scopes().note(ScopeNote::Extended(extended));
        self.scopes().enter(ScopeForm::Binding);
        let value = self.unlifted(&matched.value, at);
        let bound = self.bound(arm, &matched.value, &value);
        self.scopes().leave(&Walked::at(bound), LeftValue::Unused);
        let walked = BlockWalk::new(self.walk).items(&arm.body, bound);
        self.scopes().leave(&walked, LeftValue::OfArm(arm, matched));
        walked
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
            if !scrutinee.ty.is_reference() {
                self.scopes().declare(binder);
            }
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

    fn scopes(&mut self) -> &mut DropScopes<'w> {
        self.walk.builder().scopes()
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
