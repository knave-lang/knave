use super::argument_values::ArgumentValues;
use super::call_points::CallPoints;
use super::call_result::CallResult;
use super::call_site::CallSite;
use super::expression_walk::ExpressionWalk;
use super::fitted_passing::FittedPassing;
use super::holdings::Holdings;
use super::losses::{GivenToClosures, Received};
use super::lost_borrows::LostBorrows;
use super::lost_slots::LostSlots;
use super::passed_flows::PassedFlows;
use super::passed_holdings::PassedHoldings;
use super::point_id::PointId;
use super::receiving_call::ReceivingCall;
use super::stored_borrows::StoredBorrows;
use super::taken_parameter::TakenParameter;
use super::temporary_scope::TemporaryScope;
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
        let receives_a_lost_borrow = passed.iter().any(PassedHoldings::hold_a_lost_borrow);
        if stored.is_empty() && closures.is_empty() && !receives_a_lost_borrow {
            return;
        }
        let received = (passed.iter())
            .map(|passed| passed.received().into_owned())
            .fold(Holdings::default(), Holdings::merged);
        let callee = self.site.callee();
        let losses = self.walk.builder().losses();
        if !stored.is_empty() {
            let stored_borrows = received.clone().merged(called.clone());
            losses.unfollowed.push(stored_borrows);
        }
        if !closures.is_empty() {
            let given = received.clone();
            (losses.given_to_closures).push(GivenToClosures { closures, given });
        }
        losses.stored_into.extend(stored);
        if receives_a_lost_borrow {
            losses.received.push(Received {
                callee,
                point,
                held: received,
            });
        }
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
        let evaluated = values.evaluate(self.walk, called.end);
        let point = self.walk.builder().join(&[evaluated.end]);
        let passed = values.pass(evaluated.held, &mut self.walk.builder().lender(point));
        self.record_receipt(
            CallPoints {
                begun: at,
                made: point,
            },
            &called.held,
        );
        self.record_losses(point, &called.held, &passed);
        (Walked::holding(point, called.held), passed)
    }

    fn record_receipt(&mut self, points: CallPoints, called: &Holdings) {
        let leaves_temporaries = (self.walk.rules().borrow_holding_types().caution())
            .may_leave_temporaries(self.site.callee());
        let temporary_scope = leaves_temporaries.then(TemporaryScope::default);
        let call = ReceivingCall::new(points, called, temporary_scope);
        self.walk
            .builder()
            .lender(points.made)
            .receipts()
            .add_call(call);
    }
}
