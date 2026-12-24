use super::argument_passing::Passing;
use super::argument_values::ArgumentValues;
use super::call_site::CallSite;
use super::expression_walk::ExpressionWalk;
use super::holdings::Holdings;
use super::lost_borrows::LostBorrows;
use super::outlived_borrows::OutlivedBorrows;
use super::passed_flows::PassedFlows;
use super::passed_holdings::PassedHoldings;
use super::point_id::PointId;
use super::walked::Walked;
use crate::types::PassedCall;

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
        let tied = self.site.tied_call();
        let flows = tied.and_then(|call| PassedFlows::of(call, &*self.walk));
        let lost = self.lost_borrow(&called.held, flows.as_ref());
        let kept = (self.site).result_holdings((called.held, passed), flows.as_ref());
        let captured = flows.map_or_else(Holdings::default, |flows| {
            flows.captured(&mut self.walk.builder().lender(called.end))
        });
        let held = kept.merged(captured).merged(lost);
        Walked::holding(called.end, self.with_outlived_borrows(held))
    }

    fn with_outlived_borrows(&self, held: Holdings) -> Holdings {
        if held.is_empty() {
            return held;
        }
        let outlived = OutlivedBorrows::new(self.walk.rules());
        held.moved(&outlived.links_given_by(self.site.callee()))
    }

    fn lost_borrow(&self, called: &Holdings, flows: Option<&PassedFlows<'_>>) -> Holdings {
        let held = self.walk.held_by_a_lost_borrow();
        if held.is_empty() {
            return Holdings::default();
        }
        let call = PassedCall {
            callee: self.site.callee(),
            arguments: self.site.arguments(),
        };
        if LostBorrows::new(self.walk.rules(), call, flows).may_happen_beside(called) {
            held.clone()
        } else {
            Holdings::default()
        }
    }

    pub fn passed(&mut self, at: PointId) -> (Walked, Vec<PassedHoldings>) {
        let rules = self.walk.rules();
        let called = self.walk.expr(self.site.callee(), at);
        let passings = self
            .site
            .arguments()
            .iter()
            .enumerate()
            .map(|(position, argument)| {
                <dyn Passing>::of(argument, self.site.parameter(position), rules)
            })
            .collect();
        let values = ArgumentValues::new(self.site.arguments(), passings);
        let evaluated = values.evaluate(self.walk, called.end);
        let point = self.walk.builder().join(&[evaluated.end]);
        let passed = values.pass(evaluated.held, &mut self.walk.builder().lender(point));
        (Walked::holding(point, called.held), passed)
    }
}
