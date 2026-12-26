use super::expression_walk::ExpressionWalk;
use super::holding_rules::HoldingRules;
use super::loan_place::LoanPlace;
use super::matched_value::MatchedValue;
use super::point_id::PointId;
use super::walked::Walked;
use crate::types::{TypedArm, TypedExpr, TypedMatch};

pub struct MatchWalk<'c, 'w> {
    holding: &'w dyn HoldingRules,
    walk: &'c mut dyn ExpressionWalk<'w>,
}

impl<'c, 'w> MatchWalk<'c, 'w> {
    pub fn new(holding: &'w dyn HoldingRules, walk: &'c mut dyn ExpressionWalk<'w>) -> Self {
        Self { holding, walk }
    }

    pub fn arms(mut self, matched: &'w TypedMatch, at: PointId) -> Vec<Walked> {
        let value = self.walk.expr(&matched.value, at);
        matched
            .arms
            .iter()
            .map(|arm| self.arm(arm, &matched.value, &value))
            .collect()
    }

    fn arm(&mut self, arm: &'w TypedArm, scrutinee: &'w TypedExpr, value: &Walked) -> Walked {
        let bound = self.walk.builder().join(&[value.end]);
        if let Some(place) = self.moved_by(arm, scrutinee) {
            let mut lender = self.walk.builder().lender(bound);
            lender.move_out(place, scrutinee.span);
        }
        let matched = MatchedValue {
            ty: &scrutinee.ty,
            held: &value.held,
        };
        let changes = self.walk.builder().changes();
        for (binder, held) in self.holding.bound(&arm.pattern, matched, changes) {
            self.walk.builder().define(bound, binder, &held);
        }
        self.walk.block(&arm.body, bound)
    }

    fn moved_by(&self, arm: &'w TypedArm, scrutinee: &'w TypedExpr) -> Option<LoanPlace> {
        let takes_a_value = arm
            .pattern
            .binders()
            .into_iter()
            .any(|binder| self.walk.rules().moves(&binder.ty));
        LoanPlace::of(scrutinee).filter(|_| takes_a_value)
    }
}
