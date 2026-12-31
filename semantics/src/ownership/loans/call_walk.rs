use super::argument_values::{ArgumentValues, EvaluatedArguments};
use super::call_result::CallResult;
use super::call_site::CallSite;
use super::expression_walk::ExpressionWalk;
use super::fitted_passing::FittedPassing;
use super::holdings::Holdings;
use super::losses::GivenToClosures;
use super::lost_borrows::LostBorrows;
use super::lost_slots::LostSlots;
use super::passed_flows::PassedFlows;
use super::passed_holdings::PassedHoldings;
use super::passing::CallPoints;
use super::pending::PointRange;
use super::point_id::PointId;
use super::stored_borrows::StoredBorrows;
use super::taken_parameter::TakenParameter;
use super::walked::Walked;

pub struct CallWalk<'c, 'w> {
    walk: &'c mut dyn ExpressionWalk<'w>,
    site: CallSite<'w>,
}

impl<'c, 'w> CallWalk<'c, 'w> {
    pub fn new(walk: &'c mut dyn ExpressionWalk<'w>, site: CallSite<'w>) -> Self {
        Self { walk, site }
    }

    pub fn walk(mut self, at: PointId) -> Walked {
        let (called, passed) = self.passed(at);
        let result = CallResult::of(self.site.call(), self.walk.rules());
        let flows = (result.tied_call()).and_then(|call| PassedFlows::of(call, &*self.walk));
        let unfollowed = result.unfollowed(&called.held, &passed, flows.as_ref());
        let lost_by_the_call = self.stop_following(unfollowed);
        let lost = self.lost_borrow(&called.held, flows.as_ref());
        let kept = result.holdings((called.held, passed), flows.as_ref());
        let captured = flows.map_or_else(Holdings::default, |flows| {
            flows.captured(&mut self.walk.builder().lender(called.end))
        });
        let held = kept.merged(captured).merged(lost).merged(lost_by_the_call);
        Walked::holding(called.end, held)
    }

    pub fn passed(&mut self, at: PointId) -> (Walked, Vec<PassedHoldings>) {
        let rules = self.walk.rules();
        let called = self.walk.expr(self.site.callee(), at);
        let passings = (self.site.arguments().iter().enumerate())
            .map(|(position, argument)| {
                let parameter = TakenParameter::of_call(&self.site, position, rules);
                FittedPassing::new(argument, &parameter, rules)
            })
            .collect();
        let values = ArgumentValues::new(passings);
        let evaluated = self.evaluated(&values, called.end);
        let call = CallPoints::after(evaluated.end, self.site.callee(), self.walk);
        let passed = values.pass(evaluated.operands, (self.walk.builder(), call));
        self.record_losses(call.received(), &called.held, &passed);
        let carried = PointRange::new(called.end, call.received());
        (self.walk.builder().locals().pending()).carry(&called.held, carried);
        (Walked::holding(call.changed(), called.held), passed)
    }

    fn evaluated(&mut self, values: &ArgumentValues<'w>, at: PointId) -> EvaluatedArguments {
        if self.claims_a_written_mut(values) {
            let order = self.walk.rules().ties().emitted_order(self.site.call());
            values.evaluate_in(&order, self.walk, at)
        } else {
            values.evaluate(self.walk, at)
        }
    }

    fn claims_a_written_mut(&self, values: &ArgumentValues<'w>) -> bool {
        let kept = self.walk.rules().kept_reads().borrows();
        values.lend_a_written_mut_at_the_call()
            && !kept.operands_are_read_before_the_change_of(self.site.callee())
    }

    fn lost_borrow(&self, called: &Holdings, flows: Option<&PassedFlows<'_>>) -> Holdings {
        let held = self.walk.held_by_a_lost_borrow();
        if held.is_empty() {
            return Holdings::default();
        }
        if LostBorrows::new(self.walk.rules(), self.site.call(), flows).may_happen_beside(called) {
            held.clone()
        } else {
            Holdings::default()
        }
    }

    fn stop_following(&mut self, unfollowed: Holdings) -> Holdings {
        if unfollowed.is_empty() {
            return Holdings::default();
        }
        self.walk.builder().losses().unfollowed.push(unfollowed);
        LostSlots::everywhere().into()
    }

    fn record_losses(&mut self, point: PointId, called: &Holdings, passed: &[PassedHoldings]) {
        let stores = StoredBorrows::new(&self.site, self.walk.rules());
        let stored = stores.targets(called, passed);
        let closures = stores.closures(called, passed);
        let callee = self.site.callee();
        let losses = self.walk.builder().losses();
        losses.receive((callee, point), passed);
        if stored.is_empty() && closures.is_empty() {
            return;
        }
        let received = Holdings::from(passed);
        if !stored.is_empty() {
            let stored_borrows = received.clone().merged(called.clone());
            losses.unfollowed.push(stored_borrows);
        }
        if !closures.is_empty() {
            let given = received;
            (losses.given_to_closures).push(GivenToClosures { closures, given });
        }
        losses.stored_into.extend(stored);
    }
}
