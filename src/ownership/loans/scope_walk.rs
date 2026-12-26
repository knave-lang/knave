use super::access::Drop;
use super::arm_moves::ArmMoves;
use super::dropped_value::DroppedValue;
use super::expression_walk::ExpressionWalk;
use super::loan_place::LoanPlace;
use super::place_access::PlaceAccess;
use super::point_id::PointId;
use super::value_target::ValueTarget;
use super::walked::Walked;
use crate::core::OperandUse;
use crate::types::{TypedArm, TypedBinder, TypedBlock, TypedBodyItem, TypedExpr, TypedMatch};

pub struct ScopeWalk<'c, 'w> {
    walk: &'c mut dyn ExpressionWalk<'w>,
}

impl<'c, 'w> ScopeWalk<'c, 'w> {
    pub fn new(walk: &'c mut dyn ExpressionWalk<'w>) -> Self {
        Self { walk }
    }

    pub fn body(mut self, block: &'w TypedBlock, at: PointId) -> Walked {
        let walked = self.items(block, at);
        self.dropping_opaque_holders(block.items.iter().filter_map(TypedBodyItem::binder), walked)
    }

    pub fn inner_block(mut self, block: &'w TypedBlock, at: PointId) -> Walked {
        self.scope(Vec::new(), block, at)
    }

    pub fn arms(mut self, matched: &'w TypedMatch, at: PointId) -> Vec<Walked> {
        let value = self.walk.read(&matched.value, at);
        (matched.arms.iter())
            .map(|arm| self.arm(arm, &matched.value, &value))
            .collect()
    }

    fn arm(&mut self, arm: &'w TypedArm, scrutinee: &'w TypedExpr, value: &Walked) -> Walked {
        let bound = self.walk.builder().join(&[value.end]);
        let binders = arm.pattern.binders();
        let rules = self.walk.rules().move_rules();
        ArmMoves::new(&arm.pattern, scrutinee, rules)
            .take_from(&mut self.walk.builder().lender(bound));
        for binder in &binders {
            let stored = self.walk.rules().stored_references();
            let held = stored.held_by_part(&binder.ty, &scrutinee.ty, &value.held);
            self.bind(binder, scrutinee, Walked::holding(bound, held.into_owned()));
        }
        self.scope(binders, &arm.body, bound)
    }

    fn scope(
        &mut self,
        mut owned: Vec<&'w TypedBinder>,
        block: &'w TypedBlock,
        at: PointId,
    ) -> Walked {
        owned.extend(block.items.iter().filter_map(TypedBodyItem::binder));
        let walked = self.items(block, at);
        let walked = self.dropping_opaque_holders(owned.iter().copied(), walked);
        self.dropping_what_the_value_borrows(&owned, walked)
    }

    fn items(&mut self, block: &'w TypedBlock, at: PointId) -> Walked {
        (block.items.iter()).fold(Walked::at(at), |walked, item| match item {
            TypedBodyItem::Let(binder, value) if self.leaves(binder) => {
                self.untouched(value.let_block_value().unwrap_or(value), walked.end)
            }
            TypedBodyItem::Let(binder, value) => {
                let taken = self.walk.expr(value, walked.end);
                let end = self.walk.builder().join(&[taken.end]);
                self.bind(binder, value, Walked::holding(end, taken.held));
                Walked::at(end)
            }
            TypedBodyItem::Expr(value) => self.walk.expr(value, walked.end),
        })
    }

    fn leaves(&self, binder: &TypedBinder) -> bool {
        let target = ValueTarget::Binder(binder.binding);
        self.walk.rules().value_uses().by(target) == OperandUse::Untouched
    }

    fn untouched(&mut self, value: &'w TypedExpr, at: PointId) -> Walked {
        let read = match LoanPlace::of(value) {
            Some(_) => self.walk.place_root(value, at),
            None => self.walk.expr(value, at),
        };
        Walked::at(read.end)
    }

    fn bind(&mut self, binder: &'w TypedBinder, value: &TypedExpr, bound: Walked) {
        let rules = self.walk.rules();
        let builder = self.walk.builder();
        builder.define(bound.end, binder, &bound.held);
        let closures = builder.closures();
        closures.copied().bind(binder.binding, value, rules);
        closures.bind_once(binder, value);
        if !bound.holds_nothing() {
            closures.bind_hidden(binder.binding, value, rules);
        }
    }

    fn dropping_opaque_holders(
        &mut self,
        owned: impl Iterator<Item = &'w TypedBinder>,
        walked: Walked,
    ) -> Walked {
        let builder = self.walk.builder();
        let dropped: Vec<DroppedValue> = owned
            .filter_map(|binder| {
                let hidden = builder.closures().hidden_from(binder.binding)?;
                Some(DroppedValue::new(binder.binding, hidden))
            })
            .collect();
        if dropped.is_empty() {
            return walked;
        }
        let end = builder.join(&[walked.end]);
        for value in dropped {
            builder.evaluation().drop_value(end, value);
        }
        Walked::holding(end, walked.held)
    }

    fn dropping_what_the_value_borrows(
        &mut self,
        owned: &[&'w TypedBinder],
        walked: Walked,
    ) -> Walked {
        let builder = self.walk.builder();
        if walked.holds_nothing() || !builder.evaluation().loans().lends_a_capture() {
            return walked;
        }
        let end = builder.join(&[walked.end]);
        let ended = owned.iter().map(|binder| binder.binding);
        builder.evaluation().end_scope(end, ended, &walked.held);
        for binder in owned.iter().filter(|binder| !binder.ty.is_reference()) {
            let place = LoanPlace::whole(binder.binding);
            let dropped = PlaceAccess::new(place, &Drop, binder.span);
            builder.lender(end).access(dropped);
        }
        Walked::holding(end, walked.held)
    }
}
