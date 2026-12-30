use super::expression_walk::ExpressionWalk;
use super::holdings::Holdings;
use super::loan_place::LoanPlace;
use super::path_ends::PathEnds;
use super::point_id::PointId;
use super::scope_walk::ScopeWalk;
use super::walked::Walked;
use crate::ownership::loan_slots::PatternLinks;
use crate::types::{Type, TypedArm, TypedExpr, TypedMatch, TypedPattern, TypedPatternKind};

pub struct MatchWalk<'c, 'w> {
    walk: &'c mut dyn ExpressionWalk<'w>,
}

impl<'c, 'w> MatchWalk<'c, 'w> {
    pub fn new(walk: &'c mut dyn ExpressionWalk<'w>) -> Self {
        Self { walk }
    }

    pub fn walk(mut self, matched: &'w TypedMatch, at: PointId) -> Walked {
        let value = self.walk.expr(&matched.value, at);
        let arms: Vec<Walked> = matched
            .arms
            .iter()
            .map(|arm| {
                let bound = self.walk.builder().join(&[value.end]);
                if let Some(place) = self.moved_by(arm, &matched.value) {
                    let mut lender = self.walk.builder().lender(bound);
                    match arm.pattern.kind {
                        TypedPatternKind::Bind(_) => lender.move_out(place, matched.value.span),
                        _ => lender.move_part_out(place, matched.value.span),
                    }
                }
                self.bind(&arm.pattern, (&matched.value.ty, &value.held), bound);
                let binders = arm.pattern.binders();
                ScopeWalk::new(self.walk).open(&binders);
                let left = self.walk.block(&arm.body, bound);
                (self.walk.builder().exits().arms).leave((arm, matched), &left.held);
                let ended = ScopeWalk::new(self.walk).ended(left, &binders);
                match arm.body.tail() {
                    Some(tail) => PathEnds::new(self.walk).after_branch(tail, ended),
                    None => ended,
                }
            })
            .collect();
        Walked::joined(arms, self.walk.builder())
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
                self.walk.bind(at, binder, &nothing);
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
            self.walk.bind(at, binder, &bound);
        }
    }

    fn binds_a_borrow(&self, pattern: &TypedPattern) -> bool {
        let holding = &self.walk.rules().types().borrow_holding;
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
