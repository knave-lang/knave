use super::access::Move;
use super::expression_walk::ExpressionWalk;
use super::holdings::Holdings;
use super::loan_place::LoanPlace;
use super::place_access::PlaceAccess;
use super::point_id::PointId;
use super::scopes::drop_scopes::{DropScopes, LeftValue};
use super::scopes::scope_form::ScopeForm;
use super::scopes::scope_notes::ScopeNote;
use super::scopes::temporaries::extended_temporaries::ExtendedTemporaries;
use super::walked::Walked;
use super::walks::block_walk::BlockWalk;
use crate::ownership::loan_slots::PatternLinks;
use crate::types::{Type, TypedArm, TypedExpr, TypedMatch, TypedPattern};

pub struct MatchWalk<'c, 'w> {
    walk: &'c mut dyn ExpressionWalk<'w>,
}

impl<'c, 'w> MatchWalk<'c, 'w> {
    pub fn new(walk: &'c mut dyn ExpressionWalk<'w>) -> Self {
        Self { walk }
    }

    pub fn walk(mut self, matched: &'w TypedMatch, at: PointId) -> Walked {
        if self.walk.rules().drops().binds_apart(matched) {
            return self.bound_apart(matched, at);
        }
        let value = self.value_of(matched, at);
        let arms: Vec<Walked> = matched
            .arms
            .iter()
            .map(|arm| self.arm(arm, matched, &value))
            .collect();
        Walked::joined(arms, self.walk.builder())
    }

    fn arm(&mut self, arm: &'w TypedArm, matched: &'w TypedMatch, value: &Walked) -> Walked {
        self.enter_arm(arm);
        let bound = self.bound(arm, &matched.value, value);
        let walked = BlockWalk::new(self.walk).statement_or_items(&arm.body, bound);
        self.scopes()
            .leave(walked.exit(), LeftValue::OfArm(arm, matched));
        walked
    }

    fn value_of(&mut self, matched: &'w TypedMatch, at: PointId) -> Walked {
        let value = BlockWalk::new(self.walk).unlifted(&matched.value, at);
        self.walk.views().add_names_of(matched);
        value
    }

    fn enter_arm(&mut self, arm: &'w TypedArm) {
        let form = ScopeForm::Block(&arm.body);
        self.scopes().enter(form);
    }

    fn bound_apart(&mut self, matched: &'w TypedMatch, at: PointId) -> Walked {
        let arm = &matched.arms[0];
        self.enter_arm(arm);
        let extended = ExtendedTemporaries::of(&matched.value, self.walk.rules());
        self.scopes().note(ScopeNote::Extended(extended));
        let rules = self.walk.rules();
        if let Some(kept) = rules.drops().notes().of_a_match(matched) {
            self.scopes().note(kept);
        }
        self.scopes().enter(ScopeForm::Binding);
        let value = self.value_of(matched, at);
        let bound = self.bound(arm, &matched.value, &value);
        self.scopes()
            .leave((bound, &Holdings::default()), LeftValue::Unused);
        let walked = BlockWalk::new(self.walk).items(&arm.body, bound);
        self.scopes()
            .leave(walked.exit(), LeftValue::OfArm(arm, matched));
        walked
    }

    fn bound(&mut self, arm: &'w TypedArm, scrutinee: &'w TypedExpr, value: &Walked) -> PointId {
        let bound = self.walk.builder().join(&[value.end]);
        if let Some(place) = self.moved_by(arm, scrutinee) {
            let mut lender = self.walk.builder().lender(bound);
            lender.access(PlaceAccess::new(place, &Move, scrutinee.span));
        }
        self.bind(&arm.pattern, (&scrutinee.ty, &value.held), bound);
        if !scrutinee.ty.is_reference() {
            for binder in arm.pattern.binders() {
                self.scopes().declare(binder);
            }
        }
        bound
    }

    fn scopes(&mut self) -> &mut DropScopes<'w> {
        self.walk.builder().scopes()
    }

    fn bind(
        &mut self,
        pattern: &'w TypedPattern,
        (matched, held): (&Type, &Holdings),
        at: PointId,
    ) {
        if held.is_empty() || !self.binds_a_borrow(pattern) {
            let nothing = Holdings::default();
            for binder in pattern.binders() {
                self.walk.builder().define(at, binder.into(), &nothing);
            }
            return;
        }
        let values = self.walk.rules().values();
        let patterns = PatternLinks::new(values.fields().parts().program(), values);
        for (binder, links) in patterns.of(pattern, matched) {
            let kept = self.walk.rules().kept_reads();
            let bound = if kept.part_keeps_every_borrow(&binder.ty, matched) {
                held.clone().moved(&links)
            } else {
                Holdings::default()
            };
            self.walk.builder().define(at, binder.into(), &bound);
        }
    }

    fn binds_a_borrow(&self, pattern: &TypedPattern) -> bool {
        let holding = self.walk.rules().borrow_holding_types();
        (pattern.binders().into_iter()).any(|binder| holding.include(&binder.ty))
    }

    fn moved_by(&self, arm: &'w TypedArm, scrutinee: &'w TypedExpr) -> Option<LoanPlace> {
        LoanPlace::of(scrutinee).filter(|_| self.takes_a_value(arm))
    }

    fn takes_a_value(&self, arm: &TypedArm) -> bool {
        let owned = self.walk.rules().owned_types();
        (arm.pattern.binders().into_iter()).any(|binder| owned.move_when_read(&binder.ty))
    }
}
