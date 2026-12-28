use super::block_locals::{ArmHead, BlockLocals};
use super::drop_point::DropPoint;
use super::drop_scope::DropScope;
use super::dropped_temporaries::DroppedTemporaries;
use super::lenders::Lenders;
use super::lifted_lets::LiftedLets;
use super::passed::Passed;
use crate::ownership::bound_locals::{BoundLocals, TakenPart};
use crate::ownership::loan_slots::{CoercedReferences, WantedSlots};
use crate::types::{
    ReturnedValues, Type, TypedBlock, TypedControl, TypedExpr, TypedExprKind, TypedMatch,
};

pub(super) struct DropPoints<'w, 'p, 'e> {
    pub lenders: &'w Lenders<'p>,
    pub scope: DropScope<'e>,
}

impl<'w, 'p, 'e> DropPoints<'w, 'p, 'e> {
    pub(super) fn at_the_owner(&self, lifted: &'e TypedExpr) -> Vec<DropPoint<'w, 'p, 'e>> {
        let is_lifted = self.lenders.build_a_temporary(lifted)
            && self.scope.lifts(lifted, self.lenders.program);
        let point = is_lifted.then(|| self.of_the_statement(lifted, WantedSlots::all()));
        point.into_iter().collect()
    }

    pub(super) fn at_the_head_of(
        &self,
        taken: TakenPart<'e>,
        binder: &TypedExpr,
    ) -> Vec<DropPoint<'w, 'p, 'e>> {
        let sole_arm = taken.taken_from.sole_sure_arm(self.lenders.program);
        if sole_arm.is_none() || !self.scope.ends_before_the_result() {
            return Vec::new();
        }
        let wanted = (self.lenders.holders).of_the_match(taken, binder, &WantedSlots::all());
        vec![self.of_the_statement(taken.matched(), wanted)]
    }

    pub(super) fn at_the_statement_of(&self, value: &'e TypedExpr) -> Vec<DropPoint<'w, 'p, 'e>> {
        vec![self.of_the_statement(value, WantedSlots::all())]
    }

    fn of_the_statement(&self, value: &'e TypedExpr, wanted: WantedSlots) -> DropPoint<'w, 'p, 'e> {
        let locals = BlockLocals::from(BoundLocals::in_value(value, self.lenders.parts))
            .lifting(LiftedLets::of(value));
        let temporaries = (self.scope).dropped_with_the_statement_of(value, self.lenders.program);
        DropPoint::new(locals, temporaries, vec![(value, wanted)])
    }

    pub(super) fn at_the_end_of(
        &self,
        block: &'e TypedExpr,
        passed: Passed,
    ) -> Vec<DropPoint<'w, 'p, 'e>> {
        if !self.lenders.program.type_holds_borrow(&block.ty) {
            return Vec::new();
        }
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
            TypedExprKind::Call(callee, _) if let TypedExprKind::Fn(lambda) = &callee.kind => {
                vec![
                    end.of(block, LiftedLets::default()),
                    end.of_the_body(&lambda.body),
                ]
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
        let locals = BlockLocals::from(BoundLocals::in_value(block, self.points.lenders.parts))
            .lifting(lifted);
        let values = ReturnedValues::new(self.points.lenders.program).of_value(block);
        DropPoint::new(locals, self.dropped_temporaries(), self.leaving(values))
    }

    fn of_the_body(&self, body: &'e TypedBlock) -> DropPoint<'w, 'p, 'e> {
        let locals = self.locals_of(body);
        self.of_a_body((body, locals), DroppedTemporaries::All)
    }

    fn of_each_arm(&self, matched: &'e TypedMatch) -> Vec<DropPoint<'w, 'p, 'e>> {
        (matched.arms.iter())
            .map(|arm| {
                let head = ArmHead {
                    pattern: &arm.pattern,
                    matched: &matched.value,
                };
                let locals = self.locals_of(&arm.body).in_the_arm(head);
                self.of_a_body((&arm.body, locals), self.dropped_temporaries())
            })
            .collect()
    }

    fn of_a_body(
        &self,
        (body, locals): (&'e TypedBlock, BlockLocals<'w, 'p, 'e>),
        temporaries: DroppedTemporaries<'p>,
    ) -> DropPoint<'w, 'p, 'e> {
        let mut values = Vec::new();
        ReturnedValues::new(self.points.lenders.program)
            .visit_values(body, |value| values.push(value));
        DropPoint::new(locals, temporaries, self.leaving(values))
    }

    fn locals_of(&self, body: &'e TypedBlock) -> BlockLocals<'w, 'p, 'e> {
        BlockLocals::from(BoundLocals::in_body(body, self.points.lenders.parts))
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
