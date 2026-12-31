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
use super::pending::PointRange;
use super::point_id::PointId;
use super::stored_borrows::StoredBorrows;
use super::taken_parameter::TakenParameter;
use super::waiting::CallWait;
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
        let awaited = result.kept_until_the_call(&passed, flows.as_ref());
        let kept = result.holdings((called.held, passed), flows.as_ref());
        let captured = flows.map_or_else(Holdings::default, |flows| {
            flows.captured(&mut self.walk.builder().lender(called.end))
        });
        let followed = kept.merged(captured).merged(awaited.into());
        let held = followed.merged(lost).merged(lost_by_the_call);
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
        let point = self.walk.builder().join(&[evaluated.end]);
        let passed = values.pass(evaluated.arguments, (self.walk.builder(), point));
        let wait = CallWait {
            evaluated_at: called.end,
            called_at: point,
        };
        self.record_losses(wait, &called.held, &passed);
        let carried = PointRange::new(called.end, point);
        (self.walk.builder().locals().pending()).carry(&called.held, carried);
        (Walked::holding(point, called.held), passed)
    }

    fn evaluated(&mut self, values: &ArgumentValues<'w>, at: PointId) -> EvaluatedArguments {
        if !values.lend_a_written_mut_at_the_call() {
            return values.evaluate(self.walk, at);
        }
        let order = self.walk.rules().ties().emitted_order(self.site.call());
        if values.leave_their_written_order(&order)
            && self.walk.rehearsed_calls().admit(self.site.callee())
        {
            self.rehearse_the_written_order(values, at);
        }
        values.evaluate_in(&order, self.walk, at)
    }

    fn rehearse_the_written_order(&mut self, values: &ArgumentValues<'w>, at: PointId) {
        let evaluated = values.evaluate(self.walk, at);
        let called_at = self.walk.builder().join(&[evaluated.end]);
        values.pass(evaluated.arguments, (self.walk.builder(), called_at));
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

    fn record_losses(&mut self, wait: CallWait, called: &Holdings, passed: &[PassedHoldings]) {
        let stores = StoredBorrows::new(&self.site, self.walk.rules());
        let stored = stores.targets(called, passed);
        let closures = stores.closures(called, passed);
        let callee = self.site.callee();
        let losses = self.walk.builder().losses();
        losses.receive((callee, wait), passed);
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

#[cfg(test)]
mod tests {
    use crate::ownership::loans::loan_source::LoanSource;

    struct ChangesOfW;

    impl ChangesOfW {
        const FUNCTIONS: &str = r#"
(type grown! (fn ((mut (vec int)) int) (mut (vec int))))
(defn grown! (items item) (push! items item) items)
(type same! (fn ((mut (vec int))) (mut (vec int))))
(defn same! (items) items)
(defn add! (items item) (push! items item) item)
(type fill! (fn ((mut (vec int)) (mut (vec int)) int) int))
(defn fill! (left right item) (push! left item) (push! right item) item)
"#;

        fn walked_in(call: &str) -> usize {
            let text = format!(
                "(defn main ()\n  (local v (vec 1))\n  (local w (vec 1))\n  (local k (vec 1))\n  (println {call}))\n{}",
                Self::FUNCTIONS
            );
            LoanSource::new(&text)
                .report()
                .matches("change `w`")
                .count()
        }
    }

    #[test]
    fn a_call_whose_arguments_run_as_written_is_walked_once() {
        assert_eq!(
            ChangesOfW::walked_in("(fill! (mut v) (same! (mut w)) (len k))"),
            1
        );
    }

    #[test]
    fn a_call_that_lends_only_a_written_mut_is_walked_once() {
        assert_eq!(ChangesOfW::walked_in("(add! (mut w) (len w))"), 1);
    }

    #[test]
    fn a_call_whose_later_argument_runs_first_is_walked_in_both_orders() {
        assert_eq!(
            ChangesOfW::walked_in("(fill! (mut v) (same! (mut w)) (len v))"),
            2
        );
    }

    #[test]
    fn a_call_inside_a_rehearsed_one_is_rehearsed_once() {
        let inner = "(fill! (mut v) (same! (mut w)) (len v))";
        let outer = format!("(fill! (mut v) (grown! (mut k) {inner}) (len v))");
        assert_eq!(ChangesOfW::walked_in(&outer), 3);
    }
}
