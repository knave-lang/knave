use super::borrow_walk::BorrowWalk;
use super::expression_walk::ExpressionWalk;
use super::holdings::Holdings;
use super::loan_place::LoanPlace;
use super::point_id::PointId;
use super::sibling_arms::SiblingArms;
use super::walked::Walked;
use crate::core::ReferenceKind;
use crate::ownership::loan_slots::PatternLinks;
use crate::ownership::matched_place::MatchedPlace;
use crate::types::{Type, TypedArm, TypedBinder, TypedExpr, TypedMatch, TypedPattern};

pub struct MatchWalk<'c, 'w> {
    walk: &'c mut dyn ExpressionWalk<'w>,
}

impl<'c, 'w> MatchWalk<'c, 'w> {
    pub fn new(walk: &'c mut dyn ExpressionWalk<'w>) -> Self {
        Self { walk }
    }

    pub fn walk(mut self, matched: &'w TypedMatch, at: PointId) -> Walked {
        let value = self.matched_value(matched, at);
        let arms: Vec<Walked> = matched
            .arms
            .iter()
            .map(|arm| {
                let bound = self.walk.builder().join(&[value.end]);
                self.define_empty(SiblingArms::of(matched, arm).binders(), bound);
                if let Some(place) = self.moved_by(arm, &matched.value) {
                    self.walk
                        .builder()
                        .lender(bound)
                        .move_out(place, matched.value.span);
                }
                self.bind(&arm.pattern, (&matched.value.ty, &value.held), bound);
                let left = self.walk.block(&arm.body, bound);
                (self.walk.builder().arms()).leave((arm, matched), &left.held);
                left
            })
            .collect();
        Walked::joined(arms, self.walk.builder())
    }

    fn matched_value(&mut self, matched: &'w TypedMatch, at: PointId) -> Walked {
        let value = &matched.value;
        if MatchedPlace::lends_changing_parts(matched) {
            BorrowWalk::new(&mut *self.walk).walk((ReferenceKind::Shared, &value.ty), value, at)
        } else {
            self.walk.expr(value, at)
        }
    }

    fn bind(
        &mut self,
        pattern: &'w TypedPattern,
        (matched, held): (&Type, &Holdings),
        at: PointId,
    ) {
        if held.is_empty() || !self.binds_a_borrow(pattern) {
            return self.define_empty(pattern.binders().into_iter(), at);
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
            self.walk.builder().define(at, binder, &bound);
        }
    }

    fn define_empty<'b>(&mut self, binders: impl Iterator<Item = &'b TypedBinder>, at: PointId) {
        let nothing = Holdings::default();
        for binder in binders {
            self.walk.builder().define(at, binder, &nothing);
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
        let rules = self.walk.rules();
        (arm.pattern.binders().into_iter()).any(|binder| rules.moves(&binder.ty))
    }
}
