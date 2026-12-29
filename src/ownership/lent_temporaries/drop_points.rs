use super::block_locals::BlockLocals;
use super::drop_point::DropPoint;
use super::drop_scope::{DropScope, ScopeKey};
use super::dropped_temporaries::DroppedTemporaries;
use super::lenders::Lenders;
use super::lifted_lets::LiftedLets;
use super::passed::Passed;
use super::region_locals::RegionLocals;
use crate::ownership::bound_locals::TakenPart;
use crate::ownership::loan_slots::{CoercedReferences, WantedSlots};
use crate::types::{
    ReturnedValues, Type, TypedBlock, TypedControl, TypedExpr, TypedExprKind, TypedMatch,
};

pub(super) struct DropPoints<'w, 'p, 'e> {
    lenders: &'w Lenders<'p>,
    scope: DropScope<'e>,
}

impl<'w, 'p, 'e> DropPoints<'w, 'p, 'e> {
    pub(super) fn new(lenders: &'w Lenders<'p>, scope: DropScope<'e>) -> Self {
        Self { lenders, scope }
    }

    pub(super) fn end_before_the_result(&self) -> bool {
        self.scope.ends_before_the_result()
    }

    pub(super) fn asked_with(&self, passed: Passed) -> (ScopeKey, Passed) {
        (self.scope.key(), passed)
    }

    pub(super) fn at_the_owner(&self, lifted: &'e TypedExpr) -> Vec<DropPoint<'w, 'p, 'e>> {
        let is_lifted = self.scope.lifts(lifted, self.lenders.program);
        let point = is_lifted.then(|| self.of_the_statement(lifted, WantedSlots::all()));
        point.into_iter().collect()
    }

    pub(super) fn at_the_head_of(
        &self,
        taken: TakenPart<'e>,
        binder: &TypedExpr,
    ) -> Vec<DropPoint<'w, 'p, 'e>> {
        let sole_arm = taken.taken_from.sole_sure_arm(self.lenders.program);
        if sole_arm.is_none() {
            return Vec::new();
        }
        let wanted = (self.lenders.holders).of_the_match(taken, binder, &WantedSlots::all());
        vec![self.of_the_statement(taken.matched(), wanted)]
    }

    pub(super) fn at_the_statement_of(&self, value: &'e TypedExpr) -> Vec<DropPoint<'w, 'p, 'e>> {
        vec![self.of_the_statement(value, WantedSlots::all())]
    }

    fn of_the_statement(&self, value: &'e TypedExpr, wanted: WantedSlots) -> DropPoint<'w, 'p, 'e> {
        let locals = BlockLocals::new(
            RegionLocals::in_value(value, self.lenders.parts),
            LiftedLets::of(value),
        );
        let temporaries = (self.scope).dropped_with_the_statement_of(value, self.lenders.program);
        DropPoint::new(locals, temporaries, vec![(value, wanted)])
    }

    pub(super) fn at_the_end_of(
        &self,
        block: &'e TypedExpr,
        passed: Passed,
    ) -> Vec<DropPoint<'w, 'p, 'e>> {
        let end = BlockEnd {
            points: self,
            ty: &block.ty,
            wanted: passed.wanted(),
        };
        match &block.kind {
            TypedExprKind::Control(TypedControl::Match(matched))
                if matched.sole_sure_arm(self.lenders.program).is_none() =>
            {
                end.of_each_arm(matched)
            }
            _ => vec![end.of(block, passed.lifted_lets_of(block))],
        }
    }
}

struct BlockEnd<'a, 'w, 'p, 'e> {
    points: &'a DropPoints<'w, 'p, 'e>,
    ty: &'a Type,
    wanted: WantedSlots,
}

impl<'w, 'p, 'e> BlockEnd<'_, 'w, 'p, 'e> {
    fn of(&self, block: &'e TypedExpr, lifted: LiftedLets) -> DropPoint<'w, 'p, 'e> {
        let locals = BlockLocals::new(
            RegionLocals::in_value(block, self.points.lenders.parts),
            lifted,
        );
        let values = ReturnedValues::new(self.points.lenders.program).of_value(block);
        DropPoint::new(locals, self.dropped_temporaries(), self.leaving(values))
    }

    fn of_each_arm(&self, matched: &'e TypedMatch) -> Vec<DropPoint<'w, 'p, 'e>> {
        (matched.arms.iter())
            .map(|arm| self.of_the_arm(&arm.body))
            .collect()
    }

    fn of_the_arm(&self, body: &'e TypedBlock) -> DropPoint<'w, 'p, 'e> {
        let locals = BlockLocals::new(
            RegionLocals::in_body(body, self.points.lenders.parts),
            LiftedLets::default(),
        );
        let mut values = Vec::new();
        ReturnedValues::new(self.points.lenders.program)
            .visit_values(body, |value| values.push(value));
        DropPoint::new(locals, self.dropped_temporaries(), self.leaving(values))
    }

    fn dropped_temporaries(&self) -> DroppedTemporaries<'p> {
        (self.points.scope).dropped_with_a_block(self.points.lenders.program)
    }

    fn leaving(&self, values: Vec<&'e TypedExpr>) -> Vec<(&'e TypedExpr, WantedSlots)> {
        (values.into_iter())
            .map(|value| {
                let coerced = CoercedReferences::between(&value.ty, self.ty);
                (value, coerced.behind(&self.wanted))
            })
            .collect()
    }
}
