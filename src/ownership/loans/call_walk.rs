use super::adjusted_argument::AdjustedArgument;
use super::argument_values::ArgumentValues;
use super::call_site::CallSite;
use super::called_holdings::CalledHoldings;
use super::expression_walk::ExpressionWalk;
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
        if !self.result_can_hold_a_borrow() {
            return Walked::at(called.end);
        }
        let held = self.walk.called(CalledHoldings {
            site: &self.site,
            callee: called.held,
            passed,
            at: called.end,
        });
        Walked::holding(called.end, held)
    }

    fn result_can_hold_a_borrow(&self) -> bool {
        let types = self.walk.rules().borrow_holding_types();
        self.site
            .result()
            .is_none_or(|result| types.include(result))
    }

    pub fn passed(&mut self, at: PointId) -> (Walked, Vec<PassedHoldings>) {
        let rules = self.walk.rules();
        let called = self.walk.expr(self.site.callee(), at);
        let arguments = self
            .site
            .arguments()
            .iter()
            .enumerate()
            .map(|(position, argument)| {
                AdjustedArgument::new(argument, self.site.parameter(position), rules)
            })
            .collect();
        let argument_rules = self.walk.argument_rules();
        let values = ArgumentValues::new(arguments, argument_rules);
        let evaluated = values.evaluate(self.walk, called.end);
        let point = self.walk.builder().join(&[evaluated.end]);
        let held = values.held(evaluated.held, self.walk.builder().changes());
        let passed = values.pass(held, &mut self.walk.builder().lender(point));
        (Walked::holding(point, called.held), passed)
    }
}
