use super::expression_walk::ExpressionWalk;
use super::holdings::Holdings;
use super::loan_place::LoanPlace;
use super::point_id::PointId;
use super::walked::Walked;
use crate::ownership::loan_slots::{PatternLinks, SlotLinks};
use crate::types::{
    PassedCall, Type, TypedArm, TypedExpr, TypedExprKind, TypedMatch, TypedPattern,
};

pub struct MatchWalk<'c, 'w> {
    walk: &'c mut dyn ExpressionWalk<'w>,
}

impl<'c, 'w> MatchWalk<'c, 'w> {
    pub fn new(walk: &'c mut dyn ExpressionWalk<'w>) -> Self {
        Self { walk }
    }

    pub fn walk(mut self, matched: &'w TypedMatch, at: PointId) -> Walked {
        let value = self.scrutinee(&matched.value, at);
        let arms: Vec<Walked> = matched
            .arms
            .iter()
            .map(|arm| {
                let bound = self.walk.builder().join(&[value.end]);
                if let Some(place) = self.moved_by(arm, &matched.value) {
                    self.walk
                        .builder()
                        .lender(bound)
                        .move_out(place, matched.value.span);
                }
                self.bind(&arm.pattern, (&matched.value.ty, &value.held), bound);
                self.walk.block(&arm.body, bound)
            })
            .collect();
        Walked::joined(arms, self.walk.builder())
    }

    fn scrutinee(&mut self, value: &'w TypedExpr, at: PointId) -> Walked {
        match Self::reference_copied_by(value) {
            Some(reference) => {
                let read = self.walk.expr(reference, at);
                Walked::holding(read.end, read.held.moved(&SlotLinks::everywhere()))
            }
            None => self.walk.expr(value, at),
        }
    }

    fn reference_copied_by(value: &'w TypedExpr) -> Option<&'w TypedExpr> {
        let call = PassedCall::of(value)?;
        let [argument] = call.arguments else {
            return None;
        };
        let TypedExprKind::Borrow(_, borrowed) = &argument.value.kind else {
            return None;
        };
        let takes_off_a_reference = argument.layers_taken_off_for(call.parameter(0)) > 0;
        (LoanPlace::of(borrowed).is_none()
            && (takes_off_a_reference || Self::reference_copied_by(borrowed).is_some()))
        .then_some(&argument.value)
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
                self.walk.builder().define(at, binder, &nothing);
            }
            return;
        }
        for (binder, links) in
            PatternLinks::new(self.walk.rules().fields().parts()).of(pattern, matched)
        {
            let kept = self.walk.rules().kept_borrows();
            let bound = if kept.part_keeps_every_borrow(&binder.ty, matched) {
                held.clone().moved(&links)
            } else {
                Holdings::default()
            };
            self.walk.builder().define(at, binder, &bound);
        }
    }

    fn binds_a_borrow(&self, pattern: &TypedPattern) -> bool {
        let holding = self.walk.rules().borrow_holding_types();
        (pattern.binders().into_iter()).any(|binder| holding.include(&binder.ty))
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
