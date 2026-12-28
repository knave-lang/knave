use super::access::PossibleMove;
use super::expression_walk::ExpressionWalk;
use super::loan_place::LoanPlace;
use super::loan_rules::LoanRules;
use super::place_access::PlaceAccess;
use super::point_id::PointId;
use super::temporary::Temporary;
use super::walked::Walked;
use crate::types::{TypedArm, TypedMatch};

pub struct ArmEntry<'m> {
    matched: &'m TypedMatch,
    value: Walked,
}

impl<'m> ArmEntry<'m> {
    pub fn new(matched: &'m TypedMatch, value: Walked) -> Self {
        Self { matched, value }
    }

    pub fn keep_a_temporary<'w>(&self, walk: &mut dyn ExpressionWalk<'w>) {
        if self.matched.takes_a_temporary_apart() {
            let made = self.value.end;
            let temporary = Temporary::holding(&self.value.held, &self.matched.value.ty, made);
            let lender = walk.builder().lender(made);
            lender.receipts().add_temporary(temporary);
        }
    }

    pub fn enter<'w>(&self, arm: &'w TypedArm, walk: &mut dyn ExpressionWalk<'w>) -> PointId {
        let scrutinee = &self.matched.value;
        let rules = walk.rules();
        let stored = rules.stored_references();
        let bound = walk.builder().join(&[self.value.end]);
        if let Some(place) = self.moved_by(arm, rules) {
            let access = PlaceAccess::new(place, &PossibleMove, scrutinee.span);
            walk.builder().lender(bound).access(access);
        }
        for binder in arm.pattern.binders() {
            let held = stored.held_by_part(&binder.ty, &scrutinee.ty, &self.value.held);
            walk.builder().define(bound, binder, &held);
        }
        bound
    }

    fn moved_by(&self, arm: &TypedArm, rules: &LoanRules<'_>) -> Option<LoanPlace> {
        let binders = arm.pattern.binders();
        let takes_a_value = (binders.into_iter()).any(|binder| rules.moves(&binder.ty));
        LoanPlace::of(&self.matched.value).filter(|_| takes_a_value)
    }
}
