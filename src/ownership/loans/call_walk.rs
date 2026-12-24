use super::argument_passing::Passing;
use super::argument_values::ArgumentValues;
use super::call_site::CallSite;
use super::expression_walk::ExpressionWalk;
use super::outliving_holdings::UnprovenDestination;
use super::passed_holdings::PassedHoldings;
use super::point_id::PointId;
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
        self.record_unproven_flows(&passed);
        Walked::holding(called.end, self.site.result_holdings(called.held, passed))
    }

    fn record_unproven_flows(&mut self, passed: &[PassedHoldings]) {
        let Some(flows) = self.walk.rules().ties().unproven_flows() else {
            return;
        };
        let builder = self.walk.builder();
        for position in flows.past_the_function(self.site.callee()) {
            builder.flow_unproven(UnprovenDestination::PastTheFunction, passed[position].all());
        }
        if let Some(store) = flows.into_a_target(self.site.arguments()) {
            for position in store.values {
                builder.flow_unproven(
                    UnprovenDestination::Value(store.target),
                    passed[position].all(),
                );
            }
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
        let values =
            ArgumentValues::new(self.site.arguments(), passings, rules.stored_references());
        let evaluated = values.evaluate(self.walk, called.end);
        let point = self.walk.builder().join(&[evaluated.end]);
        let passed = values.pass(evaluated.held, &mut self.walk.builder().lender(point));
        (Walked::holding(point, called.held), passed)
    }
}
