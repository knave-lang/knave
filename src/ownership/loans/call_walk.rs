use super::argument_passing::Passing;
use super::argument_values::ArgumentValues;
use super::call_site::CallSite;
use super::expression_walk::ExpressionWalk;
use super::lent_temporaries::LentTemporaries;
use super::loan_place::LoanPlace;
use super::passed_holdings::PassedHoldings;
use super::point_id::PointId;
use super::stored_holdings::StoredHoldings;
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
        let (called, mut passed) = self.passed(at);
        self.lend_temporaries(&mut passed, called.end);
        self.store(&passed);
        Walked::holding(called.end, self.site.result_holdings(called.held, passed))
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

    fn lend_temporaries(&mut self, passed: &mut [PassedHoldings], point: PointId) {
        if passed.len() < 2 {
            return;
        }
        let rules = self.walk.rules();
        let temporaries = LentTemporaries::from(rules);
        for (passed, argument) in passed.iter_mut().zip(self.site.arguments()) {
            let lent = (temporaries.lent_by(argument))
                .and_then(|temporary| self.site.lent_to_the_result(temporary, rules));
            if let Some(temporary) = lent {
                passed.lend(self.walk.builder().lender(point).lend_temporary(temporary));
            }
        }
    }

    fn store(&mut self, passed: &[PassedHoldings]) {
        if passed.iter().all(PassedHoldings::holds_nothing) {
            return;
        }
        let ties = self.walk.rules().ties();
        for store in ties.stores(self.site.callee()) {
            let target = &self.site.arguments()[store.target].value;
            if let Some(place) = LoanPlace::of(target) {
                self.walk.builder().temporaries().store(StoredHoldings {
                    target: place.root(),
                    held: passed[store.value].all(),
                });
            }
        }
    }
}
