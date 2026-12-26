use super::access::Move;
use super::argument_passing::Passing;
use super::argument_values::ArgumentValues;
use super::call_site::CallSite;
use super::expression_walk::ExpressionWalk;
use super::loan_place::LoanPlace;
use super::moved_part::MovedPart;
use super::moving::Moving;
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
        for lent in self.site.arguments_lent_to_the_result(&passed) {
            (self.walk.builder().closures().results()).lend_by_a_call(lent.all());
        }
        let made = Walked::holding(called.end, self.site.result_holdings(called.held, passed));
        if !made.holds_nothing() && self.result_hides_a_value() {
            (self.walk.builder().closures().results()).hold(&made.held);
        }
        made
    }

    fn result_hides_a_value(&self) -> bool {
        let ties = self.walk.rules().ties();
        (ties.closures_in_the_result_of(self.site.callee()).hidden()).is_some()
    }

    pub fn passed(&mut self, at: PointId) -> (Walked, Vec<PassedHoldings>) {
        let rules = self.walk.rules();
        let called = self.walk.unread(self.site.callee(), at);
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
        self.move_a_closure_called_once(point);
        (Walked::holding(point, called.held), passed)
    }

    fn move_a_closure_called_once(&mut self, point: PointId) {
        let callee = self.site.callee();
        let builder = self.walk.builder();
        if let Some(place) = LoanPlace::of(callee)
            && builder.closures().is_called_once(callee)
        {
            builder.lender(point).move_out(MovedPart {
                place,
                access: &Move,
                moving: Moving::Always,
                span: callee.span,
            });
        }
    }
}
