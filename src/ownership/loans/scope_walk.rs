use super::access::Drop;
use super::arm_moves::ArmMoves;
use super::expression_walk::ExpressionWalk;
use super::holdings::Holdings;
use super::leaving_value::LeavingValue;
use super::loan_place::LoanPlace;
use super::opaque_holder::OpaqueHolder;
use super::place_access::PlaceAccess;
use super::point_id::PointId;
use super::value_target::ValueTarget;
use super::walked::Walked;
use crate::core::OperandUse;
use crate::types::{TypedArm, TypedBinder, TypedBlock, TypedBodyItem, TypedExpr, TypedMatch};

pub struct ScopeWalk<'c, 'w> {
    walk: &'c mut dyn ExpressionWalk<'w>,
    target: ValueTarget<'w>,
}

impl<'c, 'w> ScopeWalk<'c, 'w> {
    pub fn new(walk: &'c mut dyn ExpressionWalk<'w>) -> Self {
        Self {
            walk,
            target: ValueTarget::Value,
        }
    }

    pub fn giving_to(self, target: ValueTarget<'w>) -> Self {
        Self { target, ..self }
    }

    pub fn body(mut self, block: &'w TypedBlock, at: PointId) -> Walked {
        let walked = self.items(block, at);
        self.dropping_opaque_holders(block.items.iter().filter_map(TypedBodyItem::binder), walked)
    }

    pub fn inner_block(mut self, block: &'w TypedBlock, at: PointId) -> Walked {
        self.scope(&[], block, at)
    }

    pub fn arms(mut self, matched: &'w TypedMatch, at: PointId) -> Vec<Walked> {
        let value = self.walk.read_without_moving(&matched.value, at);
        (matched.arms.iter())
            .map(|arm| self.arm(arm, &matched.value, &value))
            .collect()
    }

    fn arm(&mut self, arm: &'w TypedArm, scrutinee: &'w TypedExpr, value: &Walked) -> Walked {
        let bound = self.walk.builder().join(&[value.end]);
        let binders = arm.pattern.binders();
        let rules = self.walk.rules().type_moves();
        ArmMoves::new(&arm.pattern, scrutinee, rules)
            .take_from(&mut self.walk.builder().lender(bound));
        for binder in &binders {
            let stored = self.walk.rules().stored_references();
            let held = stored.held_by_part(&binder.ty, &scrutinee.ty, &value.held);
            self.bind(binder, scrutinee, Walked::holding(bound, held.into_owned()));
        }
        self.scope(&binders, &arm.body, bound)
    }

    fn scope(&mut self, matched: &[&'w TypedBinder], block: &'w TypedBlock, at: PointId) -> Walked {
        let bound = block.items.iter().filter_map(TypedBodyItem::binder);
        let owned = matched.iter().copied().chain(bound);
        let walked = self.items(block, at);
        let walked = self.dropping_opaque_holders(owned.clone(), walked);
        if walked.holds_nothing() || !self.walk.builder().scopes().lend_a_capture() {
            return walked;
        }
        let end = (self.value_leaving(block, &walked.held))
            .map_or(walked.end, |value| self.dropping(owned, &value, walked.end));
        Walked::holding(end, walked.held)
    }

    fn items(&mut self, block: &'w TypedBlock, at: PointId) -> Walked {
        let last = block.items.len().saturating_sub(1);
        (block.items.iter().enumerate()).fold(Walked::at(at), |walked, (index, item)| match item {
            TypedBodyItem::Let(binder, value) if self.leaves(binder) => {
                self.untouched(value.let_block_value().unwrap_or(value), walked.end)
            }
            TypedBodyItem::Let(binder, value) => {
                let taken = self.walk.take(value, walked.end);
                let end = self.walk.builder().join(&[taken.end]);
                self.bind(binder, value, Walked::holding(end, taken.held));
                Walked::at(end)
            }
            TypedBodyItem::Expr(value) => {
                let target = if index == last {
                    self.target
                } else {
                    ValueTarget::Statement
                };
                self.walk.take_for(target, value, walked.end)
            }
        })
    }

    fn leaves(&self, binder: &TypedBinder) -> bool {
        let target = ValueTarget::Binder(binder.binding);
        self.walk.rules().value_uses().by(target) == OperandUse::Untouched
    }

    fn untouched(&mut self, value: &'w TypedExpr, at: PointId) -> Walked {
        let read = match LoanPlace::of(value) {
            Some(_) => self.walk.place_root(value, at),
            None => self.walk.take(value, at),
        };
        Walked::at(read.end)
    }

    fn bind(&mut self, binder: &'w TypedBinder, value: &TypedExpr, bound: Walked) {
        let rules = self.walk.rules();
        let builder = self.walk.builder();
        builder.scopes().define(bound.end, binder, &bound.held);
        let closures = builder.closures();
        closures.copied.bind(binder.binding, value);
        closures.called_once.bind(binder, value);
        if !bound.holds_nothing()
            && let Some(hidden) = closures.hiding.bind(binder.binding, value)
            && (rules.borrow_holding_types()).can_keep_a_closure(&binder.ty)
        {
            let holder = OpaqueHolder::new(binder.binding, hidden);
            builder.scopes().open(holder);
        }
    }

    fn dropping_opaque_holders(
        &mut self,
        owned: impl Iterator<Item = &'w TypedBinder> + Clone,
        walked: Walked,
    ) -> Walked {
        let mut scopes = self.walk.builder().scopes();
        let end = scopes.drop_holders_among(owned, walked.end);
        Walked::holding(end, walked.held)
    }

    fn value_leaving<'h>(
        &mut self,
        block: &TypedBlock,
        held: &'h Holdings,
    ) -> Option<LeavingValue<'h>> {
        let rules = self.walk.rules();
        if rules.value_uses().by(self.target) != OperandUse::Untouched {
            return Some(LeavingValue::Used(held));
        }
        let hiding = &self.walk.builder().closures().hiding;
        let hides_a_value = block
            .tail()
            .and_then(|value| hiding.hidden_in(value))
            .is_some();
        hides_a_value.then(|| LeavingValue::Dropped {
            held,
            hidden: self.walk.opaque_results().held().clone(),
        })
    }

    fn dropping(
        &mut self,
        owned: impl Iterator<Item = &'w TypedBinder> + Clone,
        value: &LeavingValue<'_>,
        at: PointId,
    ) -> PointId {
        let builder = self.walk.builder();
        let end = builder.join(&[at]);
        let ended = owned.clone().map(|binder| binder.binding);
        builder.scopes().end(end, ended, value);
        for binder in owned.filter(|binder| !binder.ty.is_reference()) {
            let place = LoanPlace::whole(binder.binding);
            let dropped = PlaceAccess::new(place, &Drop, binder.span);
            builder.lender(end).access(dropped);
        }
        end
    }
}
